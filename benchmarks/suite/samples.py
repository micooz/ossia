"""Resolve study assignments against pinned source manifests, never benchmark output."""

from dataclasses import asdict
from datetime import date
from hashlib import sha256
import json
from pathlib import Path

BENCH = Path(__file__).resolve().parents[1]
DATA = BENCH / "dataset/data"
META = BENCH / "dataset/metadata"


def load(path):
    return json.loads(path.read_text())


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":"))


def fingerprint(events):
    """Normalize transposition and absolute tempo, retaining relative attacks and chords."""
    attacks = sorted((e["start"], p, e["duration"]) for e in events for p in e["pitches"])
    start, key, _ = attacks[0]
    from fractions import Fraction

    unit = max(t + d - start for t, p, d in attacks)
    return sha256(
        canonical(
            [(str(Fraction(t - start, unit)), p - key, str(Fraction(d, unit))) for t, p, d in attacks]
        ).encode()
    ).hexdigest()


def check_split(cases):
    seen = {}
    for case in cases:
        marks = [
            *case["source_groups"],
            *(
                v["sha256"]
                for v in case["files"].values()
                if v["path"].endswith((".mid", ".midi", ".wav", ".musicxml", ".png", ".pdf", ".jpg"))
            ),
        ]
        if case.get("fingerprint"):
            marks.append(case["fingerprint"])
        for mark in marks:
            if seen.setdefault(mark, case["split"]) != case["split"]:
                raise ValueError("work, normalized events or bytes cross the private split")


def evidence(assessments, models):
    """Only accept evidence tied to this input and all active weight files."""
    verdict = "verified" if models else "unknown"
    for model, weights in models.items():
        entry = assessments.get(model, {})
        if entry.get("overlap") in ("known-overlap", "training-corpus"):
            return entry["overlap"]
        if not (
            entry.get("overlap") == "post-training-evidence"
            and entry.get("evidence")
            and entry.get("publication_evidence")
            and entry.get("first_publication")
            and entry.get("training_cutoff")
            and date.fromisoformat(entry["first_publication"]) > date.fromisoformat(entry["training_cutoff"])
            and weights
            and weights == entry.get("weight_sha256")
        ):
            verdict = "unknown"
    return verdict


def assess(row, policy, specialist):
    """Assess the requested stages before execution. Verify pins again on the actual results."""
    trial = row["trial"]
    models = [trial["model"]] if trial["model"] else []
    if trial["mode"].startswith("enhance"):
        models.append("realesrgan")
    if trial["timing"] in ("duet", "beat-this"):
        models.append(trial["timing"])
    if trial["mode"] == "auto-enabled":
        models.append("beat-this")
    group = row["group"]
    if group == "studies":
        return "synthetic-holdout" if row["split"] == "test" else "synthetic-development"
    source = row["files"].get("input", row["files"].get("jpg"))["sha256"]
    assessed = policy["assessments"].get(group, {})
    stages = {}
    for model in models:
        entry = assessed.get(model, {"overlap": "unknown"})
        if entry["overlap"] == "post-training-evidence" and entry.get("input_sha256") != source:
            entry = {"overlap": "unknown"}
        stages[model] = entry
    row["training"] = dict(
        checked_on=policy["checked_on"], source=policy["sources"].get(group), stages=stages
    )
    risk = evidence(stages, dict.fromkeys(models))
    if risk in ("known-overlap", "training-corpus"):
        if not specialist:
            raise ValueError(f"training overlap on {group} is specialist only")
        return "training-risk"
    return "real-regression"


class Catalog:
    def __init__(self, private, synthetic=True):
        self.samples = {}
        if not synthetic:
            return
        for folder in ["benchmark", "private"] if private else ["benchmark"]:
            base = Path(folder) / "studies-v1"
            directory = DATA / base
            if folder == "private" and (
                directory.is_symlink()
                or directory.parent.is_symlink()
                or directory.stat().st_mode & 0o077
                or directory.parent.stat().st_mode & 0o077
            ):
                raise ValueError("private study bank must be owner-only")
            document = load(directory / "manifest.json")
            for row in document["cases"]:
                if row["id"] in self.samples or row["split"] != (
                    "test" if folder == "private" else "development"
                ):
                    raise ValueError("duplicate or misplaced study")
                if any(
                    not (directory / f["path"]).resolve().is_relative_to(directory.resolve())
                    for f in row["files"].values()
                ):
                    raise ValueError("study outside expected split")
                files = {k: dict(v, path=str(base / v["path"])) for k, v in row["files"].items()}
                reference = DATA / files["reference.json"]["path"]
                if digest(reference) != files["reference.json"]["sha256"]:
                    raise ValueError("study reference changed")
                fp = fingerprint(load(reference)["events"])
                self.samples[row["id"]] = dict(row, files=files, fingerprint=fp)
        check_split(self.samples.values())

    def real(self, name):
        if name.startswith(("C0", "R1", "12148")):
            hand = name.startswith("12148")
            manifest = load(
                BENCH / ("cases/generated/debussy/omr-cases.json" if hand else "cases/omr/cases.json")
            )
            base = Path("benchmark/debussy") if hand else Path(".")
            path = DATA / base / "omr-catalog.json" if hand else BENCH / "dataset/manifest.json"
            if digest(path) != manifest["dataset_manifest_sha256"]:
                raise ValueError("OMR source catalog mismatch")
            catalog = {i["path"]: i for i in load(path)["files"]}
            row = next(c for c in manifest["cases"] if c["id"] == name)
            refs = row.get("files") or {
                k: f"score-images/collabscore/{name}.{k}"
                for k in ["jpg", "musicxml", "annotations.json", "mei"]
            }
            files = {k: dict(path=str(base / v), sha256=catalog[v]["sha256"]) for k, v in refs.items()}
            return dict(
                row, files=files, work=name.split("_f")[0], origin="debussy" if hand else "collabscore"
            )
        if name.startswith("groove-"):
            pairs = load(META / "groove/catalog.json")["files"]
            i = (int(name.split("-")[1]) - 1) * 2
            mid, wav = pairs[i : i + 2]
            if Path(mid["path"]).with_suffix(".wav") != Path(wav["path"]):
                raise ValueError("unpaired Groove recording")
            return dict(
                files={"input": wav, "performance_reference": mid},
                work=name,
                origin="groove",
                drumMap={"22": 42, "26": 46},
            )
        for piece in load(META / "smd/recordings.json"):
            if name == piece["piece"]:
                files = {
                    k: dict(path=f"audio/smd/{name}/{fn}", sha256=piece[h + "_sha256"])
                    for k, h, fn in [
                        ("input", "audio", "audio.wav"),
                        ("performance_reference", "midi", "performance.mid"),
                    ]
                }
                return dict(files=files, work=name, origin="smd")
        for path, origin in [
            ("midi/corpus-piano-performances", "asap"),
            ("midi/corpus-piano-rhythm", "asap"),
            ("midi/corpus-urmp-expanded", "urmp"),
            ("audio/muscriptor/corpus-expanded", "urmp"),
            ("audio/mobimml-piano/corpus-expanded", "maestro"),
            ("real/benchmark-kraisler-audio-expanded", "kraisler"),
            ("midi/corpus-piano-validation", "asap"),
            ("generated/pianovam/corpus", "pianovam"),
        ]:
            if path.startswith("generated/") and not name.startswith("pianovam"):
                continue
            for row in load(BENCH / "cases" / f"{path}.json"):
                if row["id"] == name:
                    if origin == "asap":
                        for f in row["files"].values():
                            f["path"] = "midi-notation/" + f["path"]
                    work = row["files"].get("reference_visual", {}).get("sha256") or row.get("title", name)
                    return dict(row, work=work, origin=origin)
        raise ValueError(f"no catalog entry for {name}")

    def resolve(self, r):
        source = self.samples.get(r.sample) or self.real(r.sample)
        synthetic = r.sample in self.samples
        bank = source["files"]
        files = {}
        if r.route == "midi" and source.get("origin") in ("smd", "kraisler"):
            files = {"input": bank["performance_reference"]}
        elif not synthetic:
            files = bank
        elif r.route == "omr":
            image = {"pdf": "score.pdf", "skew": "skew.png", "blur": "blur.png"}.get(r.mode, "page-1.png")
            files = dict(jpg=bank[image], musicxml=bank["score.musicxml"], score_midi=bank["written.mid"])
        elif r.route == "midi":
            files = dict(
                input=bank["performance.mid" if r.mode == "performance" else "written.mid"],
                reference_midi=bank["written.mid"],
                reference_visual=bank["score.musicxml"],
            )
        else:
            files = dict(
                input=bank["clean.wav" if r.mode in ("original", "low-rate") else r.mode + ".wav"],
                performance_reference=bank[
                    r.mode + ".mid" if r.mode in ("crop", "splice") else "performance.mid"
                ],
            )
        files = {k: dict(path=v["path"], sha256=v["sha256"]) for k, v in files.items()}
        split = source.get("split", "development") if synthetic else "development"
        origin = source.get("origin", "studies")
        work = source.get("work", r.sample)
        data = dict(
            id=r.sample,
            group=origin,
            split=split,
            files=files,
            work=work,
            source_groups=source.get("source_groups", [work]),
            feature=source.get("feature", origin),
        )
        for key in (
            "measure_numbers",
            "authorNoteLabelsFormat",
            "drumMap",
            "instrument",
            "title",
            "fingerprint",
        ):
            if key in source:
                data[key] = source[key]
        if r.route != "omr":
            data["midiNotation"] = (
                dict(engine="duet") if r.timing == "duet" else dict(engine="ossia", beatSource=r.timing)
            )
            if r.mode == "select":
                data["midiNotation"]["partSelection"] = {"include": {"programs": [40]}}
                data["selectedProgram"] = 40
            if r.mode.startswith("auto-"):
                data["midiNotation"].update(
                    pickupSixteenths=2, timeSignature=dict(numerator=2, denominator=4)
                )
            if r.route == "audio":
                data["modelService"] = r.model
                if r.hint:
                    data["audioOptions"] = dict(instruments=r.hint.split(","))
        data["trial"] = asdict(r)
        return data
