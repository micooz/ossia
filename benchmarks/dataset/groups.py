"""Shared acquisition and offline verification of public evaluation inputs."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import urllib.parse
import urllib.request

from catalog import GROUPS, ROOT, digest, target_path, valid
from fetch_kraisler import run as archive_members
import recordings

CASES = ROOT.parent / "cases"
DAILY = ("collabscore", "urmp", "urmp-references")
PROFILES = {"daily": DAILY, "full": (*DAILY, "asap", "groove", "debussy", "smd")}
CORPORA = {
    "urmp-references": ["midi/corpus-urmp-expanded", "audio/muscriptor/corpus-expanded"],
    "asap": ["midi/corpus-piano-performances", "midi/corpus-piano-rhythm"],
    "piano-validation": ["midi/corpus-piano-validation"],
    "guitarset": ["audio/muscriptor/corpus-guitarset"],
    "midi": ["midi/corpus"],
}
ARCHIVES = ("kraisler", "groove")
ALL = (*GROUPS, *CORPORA, *ARCHIVES, *recordings.ARCHIVES, "debussy", "openscore", "asap-pages", "musicxml")


def arguments(parser):
    parser.add_argument("--group", action="append", choices=ALL)
    parser.add_argument("--profile", choices=PROFILES)
    parser.add_argument("--data-dir", type=Path, default=ROOT / "data")
    args = parser.parse_args()
    groups = [*PROFILES.get(args.profile, ()), *(args.group or ())]
    if "musicxml" in groups and args.data_dir.resolve() != (ROOT / "data").resolve():
        parser.error("the MusicXML converter suite uses its own corpus directory")
    return args.data_dir, list(dict.fromkeys(groups or ["collabscore"]))


def corpus(name, data, verify):
    manifest = CASES / (name + ".json")
    if name.startswith("midi/") and name != "midi/corpus-urmp-expanded":
        data = data / "midi-notation"
    if not verify:
        subprocess.run([sys.executable, str(ROOT.parent / "pipeline/fetch.py"),
                        "--manifest", str(manifest), "--data-dir", str(data)], check=True)
    for row in json.loads(manifest.read_text()):
        for file in row["files"].values():
            path = target_path(data, file)
            if not path.is_file() or digest(path) != file["sha256"]:
                raise ValueError(f"missing or mismatched: {path}")
    print(f"Verified {name}")


def openscore(data, verify, download):
    path = ROOT / "metadata/openscore/catalog.json"
    entries = json.loads(path.read_text())["files"]
    missing = [f for f in entries if not valid(target_path(data, f), f)]
    if missing and not verify:
        with tempfile.TemporaryDirectory() as tmp:
            file = "test-00000-of-00001.parquet"
            url = ("https://huggingface.co/datasets/zzsi/openscore/resolve/"
                   "5f4e3a279df5f859d15b547d19ba19c85f698238/pages_transcribed/" + file)
            download(dict(path=file, url=url, bytes=104754716,
                          sha256="b934b0e631dc4d81fb124f055997a636791df1dc7b0fd77beeeb3828b1de1666"), Path(tmp))
            subprocess.run([sys.executable, str(CASES / "omr/openscore/prepare.py"),
                            str(Path(tmp) / file), "--data-dir", str(data)], check=True)
    for entry in entries:
        if not valid(target_path(data, entry), entry):
            raise ValueError(f"missing or mismatched: {entry['path']}")
    print(f"Verified {len(entries)} OpenScore files")


def asap_pages(data, verify):
    for manifest in ("samples.json", "ending-samples.json"):
        cases = json.loads((CASES / "omr/copisteria" / manifest).read_text())
        for row in cases["samples"]:
            source = row["path"]
            if not source.endswith(".musicxml"):
                source += "/xml_score.musicxml"
            path = target_path(data, {"path": "score-images/asap-source/" + source})
            if not path.exists() and not verify:
                url = ("https://raw.githubusercontent.com/fosfrancesco/asap-dataset/"
                       + cases["datasetRevision"] + "/" + urllib.parse.quote(source))
                with urllib.request.urlopen(url, timeout=60) as response:
                    content = response.read(16 * 1024 * 1024)
                if hashlib.sha256(content).hexdigest() != row["sha256"]:
                    raise ValueError(f"ASAP score mismatch: {source}")
                path.parent.mkdir(parents=True, exist_ok=True)
                with path.open("xb") as stream:
                    stream.write(content)
            if not path.is_file() or digest(path) != row["sha256"]:
                raise ValueError(f"missing or mismatched: {path}")
    print("Verified ASAP source scores")


def prepare(groups, data, download=None):
    verify = download is None
    for group in groups:
        if group in CORPORA:
            for name in CORPORA[group]:
                corpus(name, data, verify)
        elif group in recordings.ARCHIVES:
            recordings.run(group, data, verify)
        elif group in ARCHIVES:
            archive_members(data, verify, group)
        elif group == "debussy":
            cmd = [sys.executable, str(ROOT / "fetch_debussy.py"), "--output", str(data / "benchmark/debussy")]
            if data.resolve() != (ROOT / "data").resolve():
                cmd += ["--cases-dir", str(data / "generated/debussy")]
            subprocess.run(cmd + (["--verify"] if verify else []), check=True)
        elif group == "asap-pages":
            asap_pages(data, verify)
        elif group == "musicxml":
            script = ROOT.parents[1] / "packages/ossia-musicxml2ly/tests/fetch.py"
            subprocess.run([sys.executable, str(script)] + (["--verify"] if verify else []), check=True)
        elif group == "openscore":
            openscore(data, verify, download)
