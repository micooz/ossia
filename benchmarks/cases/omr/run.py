"""Run scanned pages through an isolated product backend and retain evidence."""

import argparse
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from urllib.parse import urlsplit
import xml.etree.ElementTree as ET

import mido
import PIL

ROOT = Path(__file__).resolve().parents[3]
OMR = ROOT / "benchmarks/cases/omr"
sys.path.insert(0, str(OMR))
from derive import derive
from score import page_numbers, score
from structure import compare as compare_structure

sys.path.insert(0, str(ROOT / "benchmarks/pipeline"))
from metrics import evaluate, read_midi
from backend import start_backend, stop_backend

sys.path.insert(0, str(ROOT / "benchmarks/cases/musicxml"))
import roundtrip
CASES = ROOT / "benchmarks/cases/omr/cases.json"
MODEL_FILES = {
    "copisteria": ("copista-28m-trunk.onnx", "copista-28m-verifier.onnx", "copista-evidence.onnx", "copista-meta.json"),
    "homr": ("segnet_308-3296ccd40960f90ca6ab9c035cca945675d30a0f.onnx",
             "encoder_pytorch_model_509-2293bba14bfea47d9d28411339362af15fce4c31.onnx",
             "decoder_pytorch_model_509-2293bba14bfea47d9d28411339362af15fce4c31.onnx"),
}


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args])


def save(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def summary(rows, requested):
    return {
        "requested": requested,
        "attempted": len(rows),
        "completed": sum(row["status"] == "ok" for row in rows),
        "documents_created": sum(bool(row.get("document_created")) for row in rows),
        "pdf_exported": sum("sha256" in row.get("exports", {}).get("pdf", {}) for row in rows),
        "midi_exported": sum("sha256" in row.get("exports", {}).get("midi", {}) for row in rows),
        "edits_verified": sum(bool(row.get("edit_source_roundtrip")) for row in rows),
        "roundtrip_passed": sum(row["roundtrip"]["status"] == "ok" for row in rows),
        "musicxml_exported": sum("sha256" in row.get("exports", {}).get("musicxml", {}) for row in rows),
        "recognition_scored": sum(row.get("metrics", {}).get("recognition", {}).get("status") == "ok" for row in rows),
        "final_scored": sum(row.get("metrics", {}).get("final", {}).get("status") == "ok" for row in rows),
        "reference_playback_scored": sum("metrics" in row.get("playback", {}) for row in rows),
        "cases": rows,
    }


def read_source(call, document_id, source_hash):
    request = {"documentId": document_id, "expectedSourceHash": source_hash,
               "maxBytes": 262144, "maxLines": 1000}
    chunks = []
    offset = 0
    while True:
        page = call("read-source", request)
        if page["span"]["byteStart"] != offset:
            raise ValueError("non-contiguous source page")
        chunks.append(page["content"])
        offset += len(page["content"].encode("utf-8"))
        if page["complete"]:
            if offset != page["totalBytes"]:
                raise ValueError("source byte count mismatch")
            return "".join(chunks), page["span"]["end"]
        if not page["content"] or not page["next"]:
            raise ValueError("incomplete source page")
        request["start"] = {"kind": "span", "span": page["next"]}


def inputs(case, data, catalog):
    files = {}
    entries = case.get("files") or {suffix: f"score-images/collabscore/{case['id']}.{suffix}"
                                     for suffix in ("jpg", "annotations.json", "mei", "musicxml")}
    for suffix, relative in entries.items():
        item = catalog.get(relative)
        if not item:
            raise ValueError(f"missing catalog entry: {relative}")
        path = (data / relative).resolve()
        if not path.is_relative_to(data.resolve()):
            raise ValueError("sample path escapes data directory")
        if digest(path) != item["sha256"] or path.stat().st_size != item["bytes"]:
            raise ValueError(f"sample mismatch: {relative}")
        files[suffix] = path
    return files


def reference_playback(reference, numbers, directory, engine):
    tree = ET.parse(reference)
    empty_dynamics = 0
    for part in tree.getroot().findall("part"):
        if [m.get("number") for m in part.findall("measure")[:len(numbers)]] != numbers:
            raise ValueError("reference page is not a contiguous prefix in every part")
        for measure in part.findall("measure"):
            if measure.get("number") not in numbers:
                part.remove(measure)
                continue
            for direction in measure.findall("direction"):
                for kind in direction.findall("direction-type"):
                    for dynamics in kind.findall("dynamics"):
                        for element in dynamics.findall("other-dynamics"):
                            if not len(element) and not (element.text or "").strip():
                                dynamics.remove(element)
                                empty_dynamics += 1
                        if not len(dynamics):
                            kind.remove(dynamics)
                    if not len(kind):
                        ET.SubElement(kind, "words")
    selected = directory / "reference-page.musicxml"
    tree.write(selected, encoding="utf-8", xml_declaration=True)
    ly = directory / "reference-page.ly"
    convert = subprocess.run([str(engine / "bin/musicxml2ly"), "-o", str(ly), str(selected)],
                             capture_output=True, text=True, timeout=180)
    (directory / "reference-convert.log").write_text(convert.stdout + convert.stderr)
    if convert.returncode or not ly.is_file():
        raise ValueError("reference MusicXML conversion failed")
    source = ly.read_text()
    if "\\layout {}" not in source:
        raise ValueError("reference converter did not produce an expected score layout")
    # Key metadata can exceed MIDI's range. Note scoring uses sounded pitches.
    playback = r"\midi { \tempo 4 = 100 \context { \Staff \remove Key_performer } }"
    ly.write_text(source.replace("\\layout {}", f"\\layout {{}}\n  {playback}"))
    compile_result = subprocess.run([str(engine / "bin/lilypond"), "-dno-print-pages", "-o",
                                     str(directory / "reference-page"), str(ly)],
                                    capture_output=True, text=True, timeout=180)
    (directory / "reference-render.log").write_text(compile_result.stdout + compile_result.stderr)
    midi_path = directory / "reference-page.midi"
    if compile_result.returncode or not midi_path.is_file():
        raise ValueError("reference MIDI rendering failed")
    result = read_midi(midi_path)
    result["reference_preparation"] = {"empty_dynamics_removed": empty_dynamics,
                                       "key_metadata_emitted": False,
                                       "reference_midi_sha256": digest(midi_path)}
    return result


def run(args):
    args.output.mkdir(parents=True, exist_ok=False)
    configuration = json.loads(args.cases_manifest.read_text())
    if digest(args.catalog) != configuration["dataset_manifest_sha256"]:
        raise ValueError("sample catalog SHA-256 differs from pinned case manifest")
    catalog = {entry["path"]: entry for entry in json.loads(args.catalog.read_text())["files"]}
    cases = configuration["cases"]
    if args.case:
        cases = [case for case in cases if case["id"] in args.case]
        if len(cases) != len(set(args.case)):
            raise ValueError("unknown or duplicate case ID")
    model_files = MODEL_FILES.get(args.service)
    if args.service == "custom":
        if args.models or not args.remote_url or not os.environ.get("OSSIA_QUALITY_REMOTE_TOKEN"):
            raise ValueError("custom requires --remote-url and OSSIA_QUALITY_REMOTE_TOKEN, without --models")
        parsed = urlsplit(args.remote_url)
        if parsed.scheme != "http" or parsed.hostname not in ("127.0.0.1", "localhost", "::1") or parsed.username or parsed.password or parsed.query or parsed.fragment:
            raise ValueError("custom benchmark endpoint must be an unauthenticated loopback HTTP URL")
        model_files = ()
    elif not args.models:
        raise ValueError("local services require --models")
    elif model_files is None:
        model_files = tuple(str(p.relative_to(args.models)) for p in sorted(args.models.rglob("*")) if p.is_file())
        if not model_files:
            raise ValueError("Audiveris installation directory contains no files")
    model_hashes = {name: digest(args.models / name) for name in model_files}
    tessdata_hashes = {}
    if args.tessdata:
        if args.service != "audiveris":
            raise ValueError("tessdata is only supported for Audiveris")
        tessdata_hashes = {"eng.traineddata": digest(args.tessdata / "eng.traineddata")}
    enhancement_hashes = {}
    if args.enhance_dir:
        if args.input_mode not in ("original", "low-resolution", "resize-2x"):
            raise ValueError("enhancement requires an image input mode")
        enhancement_file = "realesrgan_x4_fp32.onnx" if args.enhance_model == "x4-fp32" else "realesrgan_x2_fp32.onnx"
        enhancement_hashes = {enhancement_file: digest(args.enhance_dir / enhancement_file)}
    untracked = git("ls-files", "--others", "--exclude-standard", "-z").decode().split("\0")
    untracked_hashes = {path: digest(ROOT / path) for path in untracked if path and (ROOT / path).is_file()}
    manifest = {
        "route": f"{args.service} / {args.converter}", "commit": git("rev-parse", "HEAD").decode().strip(),
        "tracked_diff_sha256": hashlib.sha256(git("diff", "--binary", "HEAD")).hexdigest(),
        "untracked_file_sha256": untracked_hashes,
        "cli_sha256": digest(args.cli), "engine_resources_sha256": digest(args.engine / "resources.json"),
        "cases_sha256": digest(args.cases_manifest), "sample_catalog_sha256": digest(args.catalog),
        "runner_sha256": digest(Path(__file__)), "scorer_sha256": digest(OMR / "score.py"),
        "backend_helper_sha256": digest(ROOT / "benchmarks/pipeline/backend.py"),
        "roundtrip_sha256": digest(Path(roundtrip.__file__)),
        "audit_sha256": digest(Path(roundtrip.__file__).with_name("audit.py")),
        "reimport_converter": "lilypond",
        "structure_scorer_sha256": digest(OMR / "structure.py"),
        "pitch_scorer_sha256": digest(ROOT / "benchmarks/cases/omr/copisteria/compare-reference.py"),
        "input_deriver_sha256": digest(OMR / "derive.py"),
        "midi_reader_sha256": digest(ROOT / "benchmarks/pipeline/metrics.py"),
        "model_revision_directory": args.models.name if args.models else "remote-unreported", "model_sha256": model_hashes,
        "tessdata_sha256": tessdata_hashes,
        "enhancement_revision": args.enhance_dir.name if args.enhance_dir else None,
        "enhancement_sha256": enhancement_hashes,
        "os": platform.platform(), "machine": platform.machine(), "python": platform.python_version(),
        "mido": mido.version_info.__str__(), "pillow": PIL.__version__, "input_mode": args.input_mode,
        "input_ids": [case["id"] for case in cases], "service": args.service, "converter": args.converter,
        "confirmation": "automatically confirm needs-confirmation for benchmark; retain reports",
    }
    provenance = args.output / "provenance"
    provenance.mkdir()
    for source, name in ((Path(__file__), "run.py"), (OMR / "score.py", "score.py"),
                         (Path(roundtrip.__file__), "roundtrip.py"),
                         (Path(roundtrip.__file__).with_name("audit.py"), "audit.py"),
                         (OMR / "structure.py", "structure.py"),
                         (OMR / "derive.py", "derive.py"),
                         (ROOT / "benchmarks/cases/omr/copisteria/compare-reference.py", "compare-reference.py"),
                         (ROOT / "benchmarks/pipeline/metrics.py", "metrics.py"),
                         (ROOT / "benchmarks/pipeline/backend.py", "backend.py"),
                         (args.cases_manifest, "cases.json")):
        shutil.copyfile(source, provenance / name)
    save(args.output / "manifest.json", manifest)
    rows = []
    with tempfile.TemporaryDirectory(prefix="ossia-copisteria-baseline-") as temporary:
        home = Path(temporary)
        binary = home / ("ossia-benchmark.exe" if os.name == "nt" else "ossia-benchmark")
        shutil.copy2(args.cli, binary)
        if args.models:
            model_parent = home / "models/omr" / args.service
            model_parent.mkdir(parents=True)
            shutil.copytree(args.models, model_parent / args.models.name, symlinks=True)
        if args.tessdata:
            target = home / "models/omr/tessdata"
            target.mkdir(parents=True)
            shutil.copyfile(args.tessdata / "eng.traineddata", target / "eng.traineddata")
        preferences = {"schemaVersion": 1, "theme": "system", "trayClickAction": "window"}
        if args.service == "custom":
            preferences.update({"ossiaOmrEnabled": True, "ossiaOmrProvider": "custom",
                                "ossiaOmrUrl": args.remote_url,
                                "ossiaOmrCustomToken": os.environ["OSSIA_QUALITY_REMOTE_TOKEN"]})
        else:
            preferences[f"{args.service}Enabled"] = True
        if args.tessdata:
            preferences["audiverisLanguages"] = ["eng"]
        if args.enhance_dir:
            enhancement_target = home / "models/omr/realesrgan" / args.enhance_dir.name
            enhancement_target.mkdir(parents=True)
            shutil.copyfile(args.enhance_dir / enhancement_file, enhancement_target / enhancement_file)
            preferences["realesrganEnabled"] = True
            preferences["realesrganModels"] = [args.enhance_model]
        (home / "preferences.json").write_text(json.dumps(preferences))
        base = [str(binary), "--home", str(home), "--port", str(args.port),
                "--engine-root", str(args.engine), "--static-dir", str(args.static)]

        def call(command, payload=None):
            result = subprocess.run(base + [command] + ([json.dumps(payload)] if payload is not None else []),
                                    capture_output=True, text=True, timeout=180)
            if result.returncode:
                raise RuntimeError(f"{command}: {result.stdout.strip()} {result.stderr.strip()}")
            value = json.loads(result.stdout)
            if value.get("error") and not value.get("state"):
                raise RuntimeError(f"{command}: {value['error']}")
            return value

        def wait(job):
            deadline = time.monotonic() + args.timeout
            while job.get("state") in ("queued", "running"):
                if time.monotonic() >= deadline:
                    raise TimeoutError(f"job timed out: {job.get('jobId')}")
                reply = call("job", {"action": "get", "jobId": job["jobId"], "waitMs": 30000, "detail": "full"})
                job = reply.get("job", reply)
            return job

        def import_score(path, target):
            payload = {"path": str(path), "musicxmlConverter": manifest["reimport_converter"], "waitMs": 30000}
            job = wait(call("import", payload))
            save(target / "import.json", job)
            result = job.get("result") or {}
            if result.get("report", {}).get("status") == "needs-confirmation":
                payload["confirmation"] = result["report"]["confirmation"]
                job = wait(call("import", payload))
                save(target / "import-confirmed.json", job)
                result = job.get("result") or {}
            if job.get("state") != "done" or not result.get("document"):
                raise RuntimeError(f"reimport failed: {job.get('error') or result.get('report', {}).get('status')}")
            return result["document"]

        def export(document, directory, fmt, filename):
            source = {"kind": "version", "versionId": document["headVersionId"]}
            target = directory / filename
            output = wait(call("output", {"source": source, "format": fmt,
                                         "outputPath": str(target), "waitMs": 30000}))
            save(directory / f"export-{fmt}.json", output)
            if output.get("state") != "done" or not target.is_file() or not target.stat().st_size:
                error = output.get("error") or {}
                raise RuntimeError(error.get("message") or f"{fmt} export produced no artifact")
            return {"sha256": digest(target), "bytes": target.stat().st_size}

        backend = start_backend(base, home, args.output / "backend.log")
        try:
            for case in cases:
                directory = args.output / case["id"]
                directory.mkdir()
                row = {"id": case["id"], "split": case["split"], "stage": "input", "status": "error"}
                row["roundtrip"] = {"status": "not-run"}
                rows.append(row)
                started = time.monotonic()
                try:
                    files = inputs(case, args.data, catalog)
                    row["input_sha256"] = {role: digest(path) for role, path in files.items()}
                    input_path = derive(files["jpg"], args.input_mode, directory)
                    row["derived_input_sha256"] = digest(input_path)
                    row["input_mode"] = args.input_mode
                    if args.enhance_dir:
                        row["stage"] = "enhance"
                        enhanced = directory / "input-enhanced.png"
                        job = wait(call("utils", {"action": "enhance-image", "path": str(input_path),
                                                  "outputPath": str(enhanced), "model": args.enhance_model}))
                        save(directory / "enhance-job.json", job)
                        if job.get("state") != "done" or not enhanced.is_file():
                            raise RuntimeError(f"enhancement job: {job.get('error', job)}")
                        input_path = enhanced
                        row["enhanced_input_sha256"] = digest(enhanced)
                    numbers = case.get("measure_numbers")
                    if numbers is None:
                        numbers = page_numbers(files["annotations.json"], files["mei"])
                    row["reference_measure_numbers"] = numbers
                    payload = {"path": str(input_path), "modelService": args.service,
                               "musicxmlConverter": args.converter, "waitMs": 30000}
                    row["stage"] = "import"
                    job = wait(call("import", payload))
                    save(directory / "import-initial.json", job)
                    if job.get("state") != "done":
                        raise RuntimeError(f"import job: {job.get('error', job)}")
                    result = job["result"]
                    report = result["report"]
                    row["import_status"] = report.get("status")
                    row["losses"] = report.get("losses")
                    row["diagnostics"] = report.get("diagnostics")
                    row["playback_error"] = report.get("playbackError")
                    row["models_used"] = report.get("modelsUsed")
                    intermediate = report.get("omrSource")
                    if intermediate and Path(intermediate).is_file():
                        shutil.copyfile(intermediate, directory / "recognized.musicxml")
                    if report["status"] == "needs-confirmation":
                        payload["confirmation"] = report["confirmation"]
                        job = wait(call("import", payload))
                        save(directory / "import-confirmed.json", job)
                        if job.get("state") != "done":
                            raise RuntimeError(f"confirmation job: {job.get('error', job)}")
                        result = job["result"]
                        report = result["report"]
                        intermediate = report.get("omrSource")
                        if intermediate and Path(intermediate).is_file():
                            shutil.copyfile(intermediate, directory / "recognized.musicxml")
                    if (directory / "recognized.musicxml").is_file():
                        row["recognized_sha256"] = digest(directory / "recognized.musicxml")
                    row["metrics"] = {}
                    if (directory / "recognized.musicxml").is_file():
                        recognized = ET.parse(directory / "recognized.musicxml").getroot()
                        row["recognized_measure_counts"] = [len(part.findall("measure")) for part in recognized.findall("part")]
                        row["metrics"]["recognition"] = (score(files["musicxml"], directory / "recognized.musicxml", numbers)
                                                         if args.input_mode != "pdf-two-page" else {"status": "not-scored-multipage"})
                        row["metrics"]["recognition_structure"] = (compare_structure(files["musicxml"], directory / "recognized.musicxml", numbers)
                                                                   if args.input_mode != "pdf-two-page" else {"status": "not-scored-multipage"})
                    else:
                        row["metrics"]["recognition"] = {"status": "unavailable"}
                    row["stage_seconds"] = {"recognition_import": time.monotonic()-started}
                    if case.get("trial") and (report.get("modelService") != args.service or
                                              report.get("musicxmlConverter") != args.converter):
                        row["stage"] = "routing"
                        raise ValueError("OMR route mismatch")
                    document = result.get("document")
                    if not document:
                        raise RuntimeError(f"no document created: {report.get('status')}")
                    row["document_created"] = True
                    row["exports"] = {}
                    export_start=time.monotonic()
                    for fmt, filename in (("ly", "score.ly"), ("pdf", "score.pdf"),
                                          ("midi", "playback.mid"), ("musicxml", "final.musicxml")):
                        row["stage"] = f"export-{fmt}"
                        try:
                            row["exports"][fmt] = export(document, directory, fmt, filename)
                        except RuntimeError as exc:
                            row["exports"][fmt] = {"status": "error", "error": str(exc)}
                            if fmt != "musicxml":
                                raise
                    row["stage_seconds"]["exports"]=time.monotonic()-export_start
                    row["stage"] = "read-playback-midi"
                    midi = read_midi(directory / "playback.mid")
                    row["playback"] = {"notes": len(midi["notes"]),
                                       "zero_duration_notes_excluded": midi["zero_duration_notes_excluded"]}
                    if not midi["notes"]:
                        raise ValueError("MIDI export has no sounding pitched notes")
                    if args.input_mode == "pdf-two-page":
                        row["playback"]["reference_status"] = "not-scored-multipage"
                    else:
                        try:
                            if "score_midi" in files:
                                reference = read_midi(files["score_midi"])
                                reference["reference_preparation"]={"reference_midi_sha256":digest(files["score_midi"])}
                            else:
                                reference = reference_playback(files["musicxml"], numbers, directory, args.engine)
                            row["playback"]["reference_notes"] = len(reference["notes"])
                            row["playback"]["reference_preparation"] = reference["reference_preparation"]
                            row["playback"]["metrics"] = evaluate(reference["notes"], midi["notes"])
                        except (OSError, EOFError, ValueError, ET.ParseError, mido.midifiles.meta.KeySignatureError,
                                subprocess.SubprocessError) as exc:
                            row["playback"]["reference_status"] = "unavailable"
                            row["playback"]["reference_error"] = str(exc)
                    candidate = directory / "final.musicxml"
                    exported = "sha256" in row["exports"]["musicxml"]
                    if exported:
                        row["stage"] = "roundtrip"
                        try:
                            row["roundtrip"] = roundtrip.check(directory, args.engine, midi["notes"], import_score, export)
                        except (OSError, EOFError, ValueError, RuntimeError, ET.ParseError,
                                mido.midifiles.meta.KeySignatureError, subprocess.SubprocessError) as exc:
                            row["roundtrip"] = {"status": "error", "error": str(exc)}
                    row["stage"] = "score"
                    row["metrics"]["final"] = (score(files["musicxml"], candidate, numbers)
                                                if exported and args.input_mode != "pdf-two-page"
                                                else {"status": "not-scored-multipage" if args.input_mode == "pdf-two-page" else "unavailable"})
                    row["metrics"]["final_structure"] = (compare_structure(files["musicxml"], candidate, numbers)
                                                           if exported and args.input_mode != "pdf-two-page"
                                                           else {"status": "not-scored-multipage" if args.input_mode == "pdf-two-page" else "unavailable"})
                    row["stage_seconds"]["score_roundtrip"]=time.monotonic()-export_start-row["stage_seconds"]["exports"]
                    row["stage"] = "edit"
                    doc_id = document["documentId"]
                    base_hash = document["sourceHash"]
                    session = call("edit", {"action": "begin", "documentId": doc_id,
                                            "baseVersionId": document["headVersionId"], "expectedSourceHash": base_hash})
                    original, end = read_source(call, doc_id, base_hash)
                    # Append by span so a full score never has to fit in a CLI argument.
                    suffix = "\n% baseline edit check\n"
                    span = {"byteStart": end["byte"], "byteEnd": end["byte"], "start": end, "end": end}
                    edit = {"span": span, "expectedText": "", "replacement": suffix}
                    write = call("write-source", {"editId": session["editId"], "expectedSourceHash": base_hash,
                                                  "change": {"kind": "edit", "edits": [edit]}, "preview": False})
                    verified, _ = read_source(call, doc_id, write["sourceHash"])
                    if verified != original + suffix:
                        raise ValueError("edited source did not round-trip")
                    checked = wait(call("check", {"editId": session["editId"],
                                                  "expectedSourceHash": write["sourceHash"], "waitMs": 30000}))
                    save(directory / "edit-check.json", checked)
                    if checked.get("state") != "done":
                        raise RuntimeError(f"edit check: {checked.get('error', checked)}")
                    version = call("commit", {"editId": session["editId"], "expectedSourceHash": write["sourceHash"],
                                              "summary": "Baseline edit check"})
                    if version.get("sourceHash") != write["sourceHash"]:
                        raise ValueError("committed source hash differs from edit")
                    row["edit_source_roundtrip"] = True
                    if not exported:
                        row["stage"] = "export-musicxml"
                        raise RuntimeError(row["exports"]["musicxml"]["error"])
                    if row["roundtrip"]["status"] != "ok":
                        row["stage"] = "roundtrip"
                        failed = [key for key, passed in row["roundtrip"].get("checks", {}).items() if not passed]
                        raise ValueError(row["roundtrip"].get("error") or ", ".join(failed))
                    row["status"] = "ok"
                    row["stage"] = "complete"
                except (OSError, EOFError, ValueError, KeyError, RuntimeError, TimeoutError, ET.ParseError,
                        mido.midifiles.meta.KeySignatureError, subprocess.SubprocessError) as exc:
                    row["error"] = str(exc)
                row["seconds"] = round(time.monotonic() - started, 2)
                save(directory / "result.json", row)
                save(args.output / "results.json", summary(rows, len(cases)))
                print(case["id"], row["status"], row["stage"], row.get("error", ""), flush=True)
        finally:
            stop_backend(backend, base)
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data", type=Path, default=ROOT / "benchmarks/dataset/data")
    parser.add_argument("--cases-manifest", type=Path, default=CASES, help="pinned page cases")
    parser.add_argument("--catalog", type=Path, default=ROOT / "benchmarks/dataset/manifest.json")
    parser.add_argument("--cli", type=Path, default=ROOT / "target/debug/ossia-desktop")
    parser.add_argument("--engine", type=Path, default=ROOT / "vendor/lilypond/2.26.0-darwin-arm64")
    parser.add_argument("--static", type=Path, default=ROOT / "packages/ui/dist")
    parser.add_argument("--models", type=Path, help="installed model or Audiveris revision directory")
    parser.add_argument("--service", choices=("copisteria", "homr", "audiveris", "custom"), default="copisteria")
    parser.add_argument("--remote-url", help="loopback HTTP endpoint for the custom remote service")
    parser.add_argument("--converter", choices=("lilypond", "ossia"), default="ossia")
    parser.add_argument("--tessdata", type=Path, help="Audiveris OCR directory containing eng.traineddata")
    parser.add_argument("--input-mode", choices=("original", "low-resolution", "resize-2x", "pdf", "pdf-two-page"), default="original")
    parser.add_argument("--enhance-dir", type=Path, help="Real-ESRGAN revision directory for an explicit paired run")
    parser.add_argument("--enhance-model", choices=("fp32", "x4-fp32"), default="fp32", help="Real-ESRGAN x2 or x4 model")
    parser.add_argument("--output", type=Path, required=True, help="new output directory")
    parser.add_argument("--port", type=int, default=18646)
    parser.add_argument("--timeout", type=int, default=900, help="maximum seconds per job")
    parser.add_argument("--case", action="append", help="run a selected case ID")
    args = parser.parse_args()
    for name in ("data", "catalog", "cases_manifest", "cli", "engine", "static", "output"):
        setattr(args, name, getattr(args, name).resolve())
    if args.models:
        args.models = args.models.resolve()
    if args.tessdata:
        args.tessdata = args.tessdata.resolve()
    if args.enhance_dir:
        args.enhance_dir = args.enhance_dir.resolve()
    rows = run(args)
    print("OSSIA_BENCHMARK_FINISHED", file=sys.stderr, flush=True)
    raise SystemExit(any(row["status"] != "ok" for row in rows))


if __name__ == "__main__":
    main()
