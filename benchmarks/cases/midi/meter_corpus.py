"""Pinned inputs and work-level isolation for the meter specialist."""

import argparse
import csv
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import sys
from urllib.parse import quote, unquote

from beat_quality import digest
from meter_controls import controls, performance

ROOT = Path(__file__).resolve().parent
ASAP = "https://raw.githubusercontent.com/fosfrancesco/asap-dataset/afc815c75c42e83a79c03feb6da8a35e77d4c6b8/"
POP = "https://raw.githubusercontent.com/music-x-lab/POP909-Dataset/d83e6edba6872a704f5d3b8b32f5cb540088dae6/"
SPLITS = ("development", "validation", "test", "controls")
ROLES = {"input": "input.mid", "annotations": "beats.txt", "reference_visual": "reference.musicxml",
         "reference_midi": "score.mid"}


@dataclass(frozen=True)
class Case:
    """A single input, with all related editions assigned to the same split."""
    split: str
    panel: str
    source: str
    files: dict
    pickup: int | None = None

    @property
    def sha(self):
        return self.files["input"]["sha256"]

    @property
    def work(self):
        folder = str(PurePosixPath(self.source).parent).casefold()
        # Keep alternate repeat editions, WTC pairs and sonata movements together.
        folder = re.sub("_no_.*", "", folder)
        folder = re.sub("^bach/(prelude|fugue)/", "bach/", folder)
        folder = re.sub(r"(sonatas/\d+)-.*", r"\1", folder)
        return re.sub(r"^(chopin/sonata_\d+)/.*", r"\1", folder)

    def materialize(self, root):
        """Verify all input identities before any inference or scoring."""
        paths = {}
        for role, info in self.files.items():
            path = root / self.sha / ROLES[role]
            if digest(path) != info["sha256"]:
                raise ValueError(f"{self.source}: SHA-256 mismatch for {role}")
            paths[role] = path
        return paths


def historical():
    """Reuse the original manifests verbatim. All previously inspected cases are development."""
    for name in ("validation", "performances", "rhythm"):
        for row in json.loads((ROOT / f"corpus-piano-{name}.json").read_bytes()):
            if row["midiNotation"].get("beatSource") == "beat-this":
                source = unquote(row["files"]["input"]["url"].removeprefix(ASAP))
                yield Case("development", "legacy-" + name, source, row["files"])


def additions():
    with (ROOT / "meter-panel.csv").open() as stream:
        for row in csv.DictReader(stream):
            source = row["source"]
            path = PurePosixPath(source)
            if path.is_absolute() or ".." in path.parts or path.suffix != ".mid":
                raise ValueError(f"invalid input path {source}")
            pop = source.startswith("POP909/")
            files = {"input": (path, row["midi_sha256"]),
                     "annotations": (path.with_name("beat_midi.txt" if pop else path.stem + "_annotations.txt"),
                                     row["annotations_sha256"])}
            if not pop:
                files.update(reference_visual=(path.with_name("xml_score.musicxml"), row["xml_sha256"]),
                             reference_midi=(path.with_name("midi_score.mid"), row["score_midi_sha256"]))
            info = {role: dict(url=(POP if pop else ASAP) + quote(str(p)), sha256=h)
                    for role, (p, h) in files.items()}
            yield Case(row["split"], "pop909" if pop else "asap", source, info)


def generated():
    for meters, halves, texture in controls():
        midi, beats, pickup = performance(meters, halves, texture)
        group = "-".join(f"{n}_{d}" for n, d in meters)
        info = {role: dict(data=data, sha256=hashlib.sha256(data).hexdigest())
                for role, data in [("input", midi), ("annotations", beats)]}
        yield Case("controls", "controls", f"controls/{group}/{texture}.mid", info, pickup)


def validate(cases):
    """Reject duplicate performances and cross-split works or file contents."""
    owners, inputs = {}, set()
    for case in cases:
        if case.split not in SPLITS or case.sha in inputs:
            raise ValueError(f"{case.source}: invalid split or duplicate MIDI")
        inputs.add(case.sha)
        for info in case.files.values():
            if not re.fullmatch("[a-f0-9]{64}", info["sha256"]):
                raise ValueError(f"{case.source}: invalid digest")
        for key in [case.work, *(info["sha256"] for info in case.files.values())]:
            if owners.setdefault(key, case.split) != case.split:
                raise ValueError(f"{case.source}: work or content crosses splits")


def panel(split):
    """Validate the entire partition even when only one split is requested."""
    cases = [*historical(), *additions(), *generated()]
    validate(cases)
    return [case for case in cases if case.split == split]


def prepare(cases, root):
    """Acquire selected public files with the shared hash-checking fetcher."""
    sys.path.insert(0, str(ROOT.parents[1] / "pipeline"))
    from fetch import fetch_corpus
    import tempfile

    public = []
    for case in cases:
        files = {}
        for role, info in case.files.items():
            relative = Path(case.sha) / ROLES[role]
            if "data" in info:
                dest = root / relative
                dest.parent.mkdir(exist_ok=True, parents=True)
                if not dest.exists():
                    with dest.open("xb") as out:
                        out.write(info["data"])
            else:
                files[role] = dict(info, path=str(relative))
        if files:
            public.append(dict(id=case.source, files=files))
    if public:
        with tempfile.TemporaryDirectory() as tmp:
            manifest = Path(tmp) / "manifest.json"
            manifest.write_text(json.dumps(public))
            fetch_corpus(manifest, root)
    for case in cases:
        case.materialize(root)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--split", required=True, choices=SPLITS)
    parser.add_argument("--data-dir", required=True, type=Path)
    args = parser.parse_args()
    prepare(panel(args.split), args.data_dir)
