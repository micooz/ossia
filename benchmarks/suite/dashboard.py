"""Validated, self-contained snapshots for the selected profile only."""

import json
import time
from collections import Counter, defaultdict
from hashlib import sha256
from html import escape
from itertools import combinations
from pathlib import Path
from statistics import mean, median

from presentation import page
from profiles import option
from preview import Preview, source_path, verify_preview
from samples import BENCH, canonical, digest, evidence, load

SCORES = {
    "识别音高": "metrics.recognition.ordered_pitch_f1",
    "识别节奏": "metrics.recognition_structure.pitch_onset_duration.f1",
    "休止": "metrics.recognition_structure.rests.f1",
    "导出谱": "metrics.final_structure.pitch_onset_duration.f1",
    "DuET 起音": "duet_timing.onset.f1",
    "DuET 起音与时值": "duet_timing.onset_and_duration.f1",
    "演奏起音（秒）": "notation_timing.onset.f1",
    "演奏时值（秒）": "notation_timing.onset_and_duration.f1",
    "平移后起音": "notation_timing.aligned_onset.f1",
    "平移后时值": "notation_timing.aligned_onset_and_duration.f1",
    "转写起音": "transcription_metrics.onset.f1",
    "转写时值": "transcription_metrics.onset_and_duration.f1",
    "乐器归属": "assignment.family_onset.f1",
    "所选声部起音": "selection.onset.f1",
    "所选声部乐器": "selection.family_onset.f1",
    "鼓键": "transcription_metrics.drums.exact.f1",
    "鼓件": "transcription_metrics.drums.family.f1",
    "播放鼓键": "playback_performance_metrics.drums.exact.f1",
    "播放鼓件": "playback_performance_metrics.drums.family.f1",
    "踏板往返一致": "pedal_roundtrip.exact",
    "踏板延长": "transcription_pedal_metrics.reference_pedal_output_raw.onset_and_duration.f1",
    "作者标注": "author_frame_metrics.onset_and_duration.f1",
    "拍点": "grid.beat.f1",
    "小节线": "grid.downbeat.f1",
    "平移后拍点": "grid.aligned_beat.f1",
    "平移后小节线": "grid.aligned_downbeat.f1",
    "小节对齐后节奏": "written.aligned.rhythm_f1",
    "小节对齐后音高与节奏": "written.aligned.pitch_rhythm_f1",
    "书面节奏": "written.rhythm_f1",
    "书面音高与节奏": "written.pitch_rhythm_f1",
    "完整小节": "written.exact_pitch_rhythm_rate",
    "播放音高": "metrics.pitch_multiset.f1",
    "播放起音": "metrics.onset.f1",
    "播放时值": "metrics.onset_and_duration.f1",
    "严格时值": "metrics.onset_and_duration_strict.f1",
    "MIDI 鼓件": "metrics.drums.family.f1",
    "MIDI 鼓键": "metrics.drums.exact.f1",
}


def field(data, path):
    for key in path.split("."):
        if not isinstance(data, dict):
            return None
        data = data.get(key)
    return data


def scores(route, result):
    if route == "musicxml":
        audit = result.get("audit") or {}
        total = audit.get("source_notes", 0) + audit.get("dest_notes", 0)
        return {"转换保真": 2 * audit["duration_and_onset_match"] / total} if total else {}
    row = result.copy()
    if "notation_timing" in row:
        # New runs also retain the original DuET fields for existing consumers.
        row.pop("duet_timing", None)
    if route == "omr":
        row["pedal_roundtrip"] = field(result, "roundtrip.pedal_roundtrip")
        row["metrics"] = {**result.get("metrics", {}), **result.get("playback", {}).get("metrics", {})}
    if route == "audio":
        row["metrics"] = {
            k: v for k, v in result.get("playback_performance_metrics", {}).items() if k != "drums"
        }
    return {label: field(row, path) for label, path in SCORES.items() if field(row, path) is not None}


def verify_outputs(directory, row):
    hashes = dict(row.get("artifact_sha256", {}))
    for fmt, name in [
        ("ly", "score.ly"),
        ("pdf", "score.pdf"),
        ("midi", "playback.mid"),
        ("musicxml", "final.musicxml"),
    ]:
        expected = field(row, f"exports.{fmt}.sha256")
        if expected:
            hashes[name] = expected
    if row.get("recognized_sha256"):
        hashes["recognized.musicxml"] = row["recognized_sha256"]
    for name, expected in hashes.items():
        if Path(name).name != name or digest(directory / name) != expected:
            raise ValueError(f"artifact changed: {name}")


def xml_reason(row):
    if row["check_passed"]:
        return ""
    if row.get("convert_exit"):
        return row.get("convert_error_kind") or "转换失败"
    if row.get("probe_exit") != 0 or not row.get("audit"):
        return "未能验证输出事件"
    if field(row, "forward.preserved") is False:
        return "空拍时长未保留"
    audit = row["audit"]
    if audit["duration_and_onset_match"] != audit["source_notes"]:
        return "起音或时值不一致"
    return "固定谱例结构或表情记号检查失败"


def record(task, row, definition):
    route = task["route"]
    cmd = task["command"]
    if route == "musicxml":
        ident = row["fixture"]
        return {
            "route": route,
            "case": ident,
            "work": ident,
            "input": row["sha256"],
            "references": {},
            "model": "MusicXML",
            "converter": row["converter"],
            "mode": "original",
            "timing": "",
            "cohort": "fixtures",
            "feature": task["id"],
            "ok": row["check_passed"],
            "stage": "complete" if row["check_passed"] else "conversion",
            "reason": xml_reason(row),
            "checks": {
                k: row[k] for k in ("forward", "feature_markers", "probe_rejections", "audit") if k in row
            },
            "scores": scores(route, row),
            "intermediate": None,
            "hint": "",
            "seconds": None,
        }
    trial = definition.get("trial", {})
    inputs = row["input_sha256"]
    if route == "omr":
        primary = inputs["jpg"]
        model = option(cmd, "--service")
        intermediate = row.get("recognized_sha256")
    else:
        primary = inputs["input"]
        model = definition.get("modelService", "MIDI")
        intermediate = row.get("artifact_sha256", {}).get("transcription.mid")
    if row["stage"] in ("input", "routing"):
        raise ValueError("unverified case input or routing")
    timing = definition.get("midiNotation", {})
    info = {
        "route": route,
        "case": trial.get("sample", row["id"]),
        "work": definition.get("work", primary),
        "input": primary,
        "references": {k: v for k, v in inputs.items() if k not in ("jpg", "input")},
        "model": model,
        "converter": option(cmd, "--converter"),
        "timing": timing.get("beatSource", timing.get("engine", "")),
        "options": timing,
        "mode": trial.get("mode", option(cmd, "--input-mode", "original")),
        "cohort": definition.get("cohort", "specialist"),
        "feature": definition.get("feature", definition.get("group", "")),
        "hint": definition.get("audioOptions", {}),
        "ok": row["status"] == "ok",
        "stage": row["stage"],
        "scores": scores(route, row),
        "intermediate": intermediate,
        "seconds": row.get("seconds"),
        "derived": row.get("enhanced_input_sha256") or row.get("derived_input_sha256"),
        "stages": row.get("stage_seconds", {}),
        "training": definition.get("training"),
        "losses": field(row, "report.losses") or row.get("losses"),
        "unavailable": {
            k: value
            for k in [
                "written",
                "grid",
                "metrics.recognition_structure",
                "metrics.final_structure",
                "playback",
            ]
            if (
                value := field(row, k + ".reason")
                or field(row, k + ".reference_error")
                or (field(row, k + ".status") if field(row, k + ".status") not in ("scored", "ok") else None)
            )
        },
        "meter": {
            "reference": row.get("meter_reference"),
            "output": row.get("meter_output"),
            "errors": field(row, "written.meter_errors"),
        },
        "completion": {
            fmt: name in row.get("artifact_sha256", {})
            for fmt, name in [
                ("midi", "output.mid"),
                ("pdf", "output.pdf"),
                ("ly", "output.ly"),
                ("musicxml", "output.musicxml"),
                ("transcription", "transcription.mid"),
            ]
            if (fmt != "musicxml" or "xml_export" in row or (route == "midi" and trial))
            and (fmt != "transcription" or route == "audio")
        },
        "used": field(row, "report.modelsUsed") if route != "omr" else row.get("models_used"),
        "reason": row.get("error")
        or field(row, "written.reason")
        or field(row, "metrics.recognition_structure.reason")
        or "",
    }
    if "duet_timing" in row:
        info["duet_timing"] = row["duet_timing"]
    if "notation_timing" in row:
        info["notation_timing"] = row["notation_timing"]
    pedal = field(row, "roundtrip.pedal_roundtrip" if route == "omr" else "pedal_roundtrip")
    if pedal is not None:
        info["pedal_roundtrip"] = pedal
    if info["mode"] == "low-rate":
        info["scores"] = {}
        info["unavailable"]["drums"] = "rate below 40 kHz, warning check only"
    if route == "omr":
        info["completion"] = dict(
            imported=bool(row.get("document_created")),
            edited=bool(row.get("edit_source_roundtrip")),
            roundtrip=field(row, "roundtrip.status") == "ok",
            **{fmt: bool(field(row, f"exports.{fmt}.sha256")) for fmt in ("midi", "pdf", "ly", "musicxml")},
        )
    return info


def group_key(row):
    return [row[k] for k in ("route", "cohort", "model", "converter", "timing", "mode", "hint")]


def controls(row):
    """Use symmetric eligibility for both orientations of an iteration pair."""
    return [row["controls"], row["work"], row["timing"], row.get("used") if row["timing"] == "auto" else None]


def aggregate(rows):
    groups = defaultdict(list)
    for row in rows:
        key = canonical(group_key(row))
        groups[key].append(row)
    out = []
    for group in groups.values():
        metrics = {}
        for metric in sorted(set().union(*(r["scores"] for r in group))):
            works = defaultdict(list)
            for row in group:
                if metric in row["scores"]:
                    works[row["work"]].append(row["scores"][metric])
            values = [mean(scores) for scores in works.values()]
            metrics[metric] = {
                "mean": mean(values),
                "median": median(values),
                "works": len(works),
                "n": sum(map(len, works.values())),
            }
        out.append(
            dict(
                **{
                    k: group[0][k]
                    for k in ("route", "cohort", "model", "converter", "timing", "mode", "hint")
                },
                n=len(group),
                ok=sum(r["ok"] for r in group),
                works=len({r["work"] for r in group}),
                metrics=metrics,
            )
        )
    return out


def key(row):
    return canonical(
        [
            row.get(k)
            for k in (
                "route",
                "cohort",
                "input",
                "references",
                "model",
                "converter",
                "mode",
                "options",
                "hint",
                "derived",
            )
        ]
    )


def comparisons(rows, previous):
    result = []

    def compare(a, b, kind):
        delta = {m: b["scores"][m] - a["scores"][m] for m in a["scores"].keys() & b["scores"].keys()}
        result.append(
            {
                "kind": kind,
                "left": a["index"],
                "right": b["index"],
                "delta": delta,
                "lost": sorted(a["scores"].keys() - b["scores"].keys()),
                "failed": a["ok"] and not b["ok"],
            }
        )

    if previous:
        old = {key(r): r for r in previous}
        if len(old) != len(previous):
            raise ValueError("duplicate baseline rows")
        for row in rows:
            prior = old.get(key(row))
            if prior and controls(prior) == controls(row):
                compare(prior, row, "版本")
    for a, b in combinations(rows, 2):
        if (a["route"], a["case"], a["cohort"]) != (b["route"], b["case"], b["cohort"]):
            continue
        differences = [k for k in ("model", "converter", "mode", "timing", "hint") if a[k] != b[k]]
        if len(differences) != 1:
            continue
        axis = differences[0]
        if axis == "mode":
            modes = {a["mode"], b["mode"]}
            base = "original"
            if modes == {"auto-enabled", "auto-disabled"}:
                base = "auto-disabled"
            elif modes & {"enhance", "enhance-x2"}:
                base = "low-resolution"
            if base not in modes or modes & {"select", "performance", "low-rate"}:
                continue
            if b["mode"] == base:
                a, b = b, a
            if a["references"] != b["references"] and b["mode"] not in ("crop", "splice"):
                continue
        elif (a["input"], a["references"]) != (b["input"], b["references"]):
            continue
        if axis == "converter" and a["converter"] == "lilypond":
            a, b = b, a
        if (
            (axis == "converter" and a["route"] in ("audio", "omr"))
            or (axis == "timing" and a["route"] == "audio")
        ) and (
            not a["intermediate"]
            or a["intermediate"] != b["intermediate"]
            or a.get("derived") != b.get("derived")
        ):
            continue
        compare(a, b, axis)
    return result


def verify_retained(root, suite, state):
    for name in ("report.html", "snapshots/complete.json"):
        if digest(root / name) != state["published"][name]:
            raise ValueError(f"changed report: {name}")
    verify_preview(root, load(root / "snapshots/complete.json"))
    for task in suite["tasks"]:
        if task["kind"] == "musicxml":
            directory = Path(state["tasks"][task["id"]]["directory"])
            for row in load(directory / "report.json").get("cases", []):
                if row.get("source_sha256"):
                    source_path(directory, row)
        if task["kind"] in ("omr", "pipeline"):
            directory = Path(state["tasks"][task["id"]]["directory"])
            for row in load(directory / "results.json")["cases"]:
                verify_outputs(directory / row["id"], row)


def actual_cohort(item, controls):
    training = item.get("training")
    if not training or item["cohort"] != "real-regression":
        return item["cohort"]
    keys = {"beat-this": "beat_model_sha256", "duet": "duet_model_sha256", "realesrgan": "enhancement_sha256"}
    default = "model_sha256" if item["route"] == "omr" else "audio_model_sha256"
    stages = training["stages"]
    weights = {stage: controls.get(keys.get(stage, default)) for stage in stages}
    if evidence(stages, weights) == "verified":
        return "verified"
    return "real-regression"


def publish(root, suite, state, baseline, history=None):
    rows = []
    checks = []
    preview = Preview(root, state["context"])
    preview_seconds = 0
    scorer = sha256()
    scorer.update((BENCH / "cases/run.py").read_bytes())
    # Scheduling and presentation changes do not alter a case's scoring controls.
    scorer.update(canonical(SCORES).encode())
    for directory in ("pipeline", "cases/midi", "cases/musicxml", "cases/omr"):
        for path in sorted((BENCH / directory).glob("*.py")):
            scorer.update(path.read_bytes())
    for t in suite["tasks"]:
        info = state["tasks"][t["id"]]
        directory = Path(info["directory"])
        if t["kind"] == "check":
            if digest(Path(info["log"])) != info["result_sha256"]:
                raise ValueError("check log changed")
            check = {"name": t["id"], "seconds": info["seconds"], "status": info["status"]}
            if "fixtures_per_converter" in t:
                report = load(directory / "report.json")
                check["fixtures"] = {k: len(v) for k, v in report["results"].items()}
                if check["fixtures"] != t["fixtures_per_converter"]:
                    raise ValueError("incomplete converter corpus")
                check["report"] = str((directory / "report.json").relative_to(root))
            checks.append(check)
            continue
        xml = t["kind"] == "musicxml"
        path = directory / ("report.json" if xml else "results.json")
        if digest(path) != info["result_sha256"]:
            raise ValueError("changed task results")
        raw = load(path)
        if not xml:
            manifest = load(BENCH.parent / t["cases"])
            cases = manifest if isinstance(manifest, list) else manifest["cases"]
            definitions = {r["id"]: r for r in cases}
        if t["kind"] == "omr":
            provenance = load(directory / "manifest.json")
        else:
            provenance = raw
        controls = {
            k: v
            for k, v in provenance.items()
            if k.endswith("_sha256")
            and k.startswith(
                (
                    "engine",
                    "beat_model",
                    "duet_model",
                    "audio_model",
                    "model_",
                    "tessdata",
                    "enhancement",
                    "lilypond",
                    "musicxml2ly",
                    "probe_",
                )
            )
        }
        controls.update(
            scorer=scorer.hexdigest(),
            platform=state["build"]["platform"],
            packages=state["inputs"]["packages"],
            python=state["inputs"]["python"],
            machine=state["build"]["machine"],
        )
        for row in raw["cases"]:
            fixture = None
            if xml:
                paths = [BENCH.parent / p for p in t.get("fixtures", [])] or list(
                    (BENCH.parent / "tests/fixtures/musicxml-conversion").glob("*.musicxml")
                )
                fixture = next((p for p in paths if p.name == row["fixture"] and digest(p) == row["sha256"]), None)
                if fixture is None:
                    raise ValueError("fixture changed")
            if not xml:
                verify_outputs(directory / row["id"], row)
            item = record(t, row, {} if xml else definitions[row["id"]])
            active = controls.copy()
            if not xml:
                active["drumMap"] = definitions[row["id"]].get("drumMap")
                active["pedal"] = option(t["command"], "--pedal-reference")
            if item["timing"] not in ("auto", "beat-this"):
                active.pop("beat_model_sha256", None)
            if item["timing"] != "duet":
                active.pop("duet_model_sha256", None)
            item["cohort"] = actual_cohort(item, active)
            item.update(index=len(rows) + 1, task=t["id"], controls=active)
            started = time.monotonic()
            item["preview"] = preview.case(t, directory, row, {} if xml else definitions[row["id"]], fixture)
            item["detail"] = preview.script(item)
            preview_seconds += time.monotonic() - started
            rows.append(item)
    if len(rows) != suite["inventory"]["cases"]:
        raise ValueError("incomplete rows")
    previous = None
    if baseline:
        if digest(baseline) != suite["baseline"]:
            raise ValueError("changed baseline")
        snapshot = load(baseline)
        if snapshot.get("version") != 2 or len(snapshot["rows"]) != snapshot["inventory"]["cases"]:
            raise ValueError("invalid or incomplete profile baseline")
        previous = snapshot["rows"]
    data = {
        "version": 2,
        "profile": suite["name"],
        "preview_seconds": round(preview_seconds, 3),
        "preview_files": sorted(preview.files),
        "baseline": suite.get("baseline"),
        "inventory": dict(suite["inventory"], cohorts=dict(Counter(r["cohort"] for r in rows))),
        "task_seconds": {name: x["seconds"] for name, x in state["tasks"].items()},
        "rows": rows,
        "checks": checks,
        "measured": sum(x["seconds"] for x in state["tasks"].values()),
        "summary": aggregate(rows),
        "comparisons": comparisons(rows, previous),
        "failures": dict(Counter(r["stage"] for r in rows if not r["ok"])),
    }
    snapshot = root / "snapshots/complete.json"
    snapshot.parent.mkdir(exist_ok=True)
    (root / "report.html").write_text(render(data, history))
    snapshot.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")


def render(data, history=None):
    """Render a complete local report directly from a profile snapshot."""
    anchor = f'<a href="{escape(history)}">迭代对比</a>' if history else ""
    return page("dashboard", data).replace("<!--__HISTORY__-->", anchor)
