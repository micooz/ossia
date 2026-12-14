"""Public conversion trials drawn from pinned third-party datasets."""

from dataclasses import dataclass, replace
import json
from pathlib import Path

SMALL = "muscriptor-small-fp32"
PIANO = "mobimml-piano"
AUTO = "dettato"
SERVICES = ("copisteria", "homr", "audiveris")
URMP = ("spring-flute", "spring-violin", "jupiter-cello")
SCANS = ("C010_0", "C035_0", "C036_0", "C307_0", "R165_1")
MANUSCRIPTS = ("12148_btv1b100758011_f10", "12148_btv1b10073993b_f4")
PIECES = ("Bach_BWV849-02", "Bartok_SZ080-03", "Chopin_Op010-04", "Ravel_JeuxDEau")


@dataclass(frozen=True)
class Trial:
    route: str
    sample: str
    model: str = ""
    mode: str = "original"
    timing: str = "midi"
    daily: bool = False
    converter: str = "ossia"
    hint: str = ""
    panel: str = "standard"


def standard():
    for model in SERVICES:
        for page in SCANS:
            yield Trial("omr", page, model, daily=page in SCANS[:2])
    for page in MANUSCRIPTS:
        yield Trial("omr", page, "copisteria")
    for part in URMP:
        for timing in ("midi", "beat-this"):
            yield Trial("midi", f"urmp-{part}-midi-{timing}", timing=timing, daily=True)
        for model in (SMALL, "muscriptor-medium-fp16"):
            yield Trial("audio", f"urmp-{part}-muscriptor", model, daily=True)
    for name in ("bach-854-lu-midi", "mozart-11-3-midi", "chopin-35-4-giltburg02-beat"):
        for timing in ("midi", "beat-this"):
            yield Trial("midi", name, mode="performance", timing=timing)
    for name in PIECES:
        for timing in ("midi", "beat-this", "duet"):
            yield Trial("audio", name, PIANO, timing=timing)
    for i in range(1, 5):
        yield Trial("audio", f"groove-{i}", AUTO, panel="drums")


def full():
    for row in standard():
        yield row
        if row.daily and (
            (row.route == "omr" and row.model == "copisteria")
            or (row.route == "midi" and "spring" in row.sample and row.timing == "midi")
            or (row.route == "audio" and "spring" in row.sample and row.model == SMALL)
        ):
            yield replace(row, converter="lilypond", daily=False, panel="converter")


SPECIALISTS = (
    "musicxml-corpus", "omr-preprocessing", "omr-models", "piano-validation",
    "piano-rhythm", "beat-meter", "duet-tempo", "audio-models", "audio-pedal",
    "ensemble-drums", "input-limits", "robustness", "historical-regressions",
)


def select(profile, name=None):
    if profile == "daily":
        return [r for r in standard() if r.daily]
    if profile == "full":
        return list(full())
    if name in ("piano-validation", "piano-rhythm"):
        path = Path(__file__).resolve().parents[1] / "cases/midi" / f"corpus-{name}.json"
        return [Trial("midi", c["id"], mode="performance", timing="beat-this", panel=name)
                for c in json.loads(path.read_text())]
    if name == "input-limits":
        return [Trial("omr", page, "copisteria", mode) for page in MANUSCRIPTS
                for mode in ("original", "low-resolution")]
    if name == "ensemble-drums":
        return [r for r in standard() if r.model == AUTO or r.model == SMALL]
    if name in ("robustness", "omr-preprocessing"):
        return [Trial("omr", page, service, mode)
                for page in ("C010_0", "R165_1")
                for service in (SERVICES if name == "omr-preprocessing" else ("copisteria",))
                for mode in ("original", "resize-2x", "low-resolution", "enhance", "enhance-x2")]
    if name == "historical-regressions":
        return [Trial("omr", "12148_btv1b100758011_f" + n, "copisteria") for n in ["10", "21"]] + [
            Trial("audio", "beethoven-5-1-mobimml", PIANO)
        ]
    if name == "duet-tempo":
        real = [*PIECES, "Beethoven_Op031No2-03", "Mozart_KV265", *[f"kraisler-{i:02}" for i in range(1, 11)]]
        return [Trial("midi", page, mode="performance", timing="duet", panel=name) for page in real] + [
            Trial("audio", page, PIANO, timing="duet", panel=name) for page in PIECES]
    if name == "beat-meter":
        return [r for r in standard() if r.timing == "beat-this"]
    if name == "audio-pedal":
        return [Trial("audio", "pianovam-2024-first30", PIANO)] + [
            Trial("audio", f"kraisler-{n:02}", PIANO) for n in range(1, 11)]
    raise ValueError(f"unknown specialist {name}")
