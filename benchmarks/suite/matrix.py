"""Fixed study assignments. A row belongs to one execution and may feed several panels."""

from dataclasses import dataclass, replace

SMALL = "muscriptor-small-fp32"
PIANO = "mobimml-piano"
AUTO = "dettato"
SERVICES = ("copisteria", "homr", "audiveris")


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


def omr():
    for model in SERVICES:
        for page in ["melody-0", "meter-2", "syncopation-3", "C010_0", "R165_1"]:
            yield Trial("omr", page, model, daily=page in ("melody-0", "C010_0"))
    for model, page in zip(SERVICES, ["piano-1", "expression-2", "ensemble-0"]):
        yield Trial("omr", page, model)
    for page in ["12148_btv1b100758011_f10", "12148_btv1b10073993b_f4"]:
        yield Trial("omr", page, "copisteria")
    for mode in ["blur", "skew", "low-resolution", "enhance"]:
        yield Trial("omr", "melody-0", "copisteria", mode, panel="robustness")
    for model in ["copisteria", "audiveris"]:
        for page in ["melody-0", "form-3"]:
            yield Trial("omr", page, model, "pdf", panel="pdf")


def midi():
    for page in ["meter-1", "piano-0", "ensemble-3", "form-1"]:
        yield Trial("midi", page, daily=page in ("meter-1", "piano-0"))
    for page in ["syncopation-1", "expression-3", "meter-3", "piano-3"]:
        yield Trial("midi", page, mode="performance", daily=page == "syncopation-1")
    # Keep ASAP out of DuET comparisons until exact training partitions are verified.
    for page in ["piano-1", "bach-854-lu-midi", "mozart-11-3-midi", "chopin-35-4-giltburg02-beat"]:
        for timing in ["midi", "beat-this", "duet"] if page == "piano-1" else ["midi", "beat-this"]:
            yield Trial("midi", page, mode="performance", timing=timing, daily=page == "piano-1")
    for case in ["urmp-spring-violin-midi-midi", "urmp-jupiter-cello-midi-midi"]:
        yield Trial("midi", case)
    for page in ["kit-0", "kit-1", "ensemble-1"]:
        yield Trial("midi", page, mode="select" if page == "ensemble-1" else "original")
    for mode in ["auto-enabled", "auto-disabled"]:
        yield Trial("midi", "meter-0", mode=mode, timing="auto")


def audio():
    for page in [
        "melody-0",
        "piano-1",
        "piano-3",
        "expression-1",
        "Bach_BWV849-02",
        "Bartok_SZ080-03",
        "Chopin_Op010-04",
        "Ravel_JeuxDEau",
    ]:
        yield Trial("audio", page, PIANO, daily=page in ("melody-0", "piano-1"))
    for model in [SMALL, AUTO]:
        for page in [
            "ensemble-0",
            "ensemble-1",
            "ensemble-2",
            "ensemble-3",
            "melody-0",
            "piano-1",
            "urmp-jupiter-cello-muscriptor" if model == SMALL else "melody-3",
        ]:
            yield Trial("audio", page, model, daily=page == "ensemble-0")
    for model in ["muscriptor-medium-fp16", "muscriptor-medium-fp8"]:
        for page in ["ensemble-0", "ensemble-1"]:
            yield Trial("audio", page, model)
    for page, hint in [
        ("ensemble-0", "acoustic_piano,violin"),
        ("ensemble-1", "acoustic_guitar,violin"),
    ]:
        yield Trial("audio", page, SMALL, hint=hint)
    for page in ["kit-0", "kit-3", "groove-1", "groove-2"]:
        yield Trial("audio", page, AUTO, daily=page == "kit-0", panel="drums")
    for model, variants in [(PIANO, ["noise", "room", "crop", "splice"]), (SMALL, ["noise", "room"])]:
        for mode in variants:
            yield Trial(
                "audio", "melody-0", model, mode, daily=model == PIANO and mode == "noise", panel="robustness"
            )
    for page in ["piano-1", "expression-1", "melody-0"]:
        for timing in ["beat-this", "duet"]:
            yield Trial("audio", page, PIANO, timing=timing)


def full():
    for row in (*omr(), *midi(), *audio()):
        yield row
        if (row.route, row.model, row.sample, row.mode, row.timing, row.hint) in {
            ("omr", "copisteria", "melody-0", "original", "midi", ""),
            ("omr", "homr", "C010_0", "original", "midi", ""),
            ("midi", "", "piano-0", "original", "midi", ""),
            ("midi", "", "syncopation-1", "performance", "midi", ""),
            ("audio", PIANO, "piano-1", "original", "midi", ""),
            ("audio", SMALL, "ensemble-0", "original", "midi", ""),
        }:
            yield replace(row, converter="lilypond", daily=False, panel="converter")


SPECIALISTS = (
    "musicxml-corpus",
    "omr-preprocessing",
    "omr-models",
    "piano-validation",
    "piano-rhythm",
    "beat-meter",
    "duet-tempo",
    "audio-models",
    "audio-pedal",
    "ensemble-drums",
    "input-limits",
    "robustness",
    "historical-regressions",
)


def select(profile, name=None):
    if profile == "daily":
        return [r for r in full() if r.daily]
    if profile == "full":
        return list(full())
    if name in ("piano-validation", "piano-rhythm"):
        import json
        from pathlib import Path

        path = Path(__file__).resolve().parents[1] / "cases/midi" / f"corpus-{name}.json"
        return [
            Trial("midi", c["id"], mode="performance", timing="beat-this", panel=name)
            for c in json.loads(path.read_text())
        ]
    if name == "input-limits":
        pages = [r for r in omr() if r.sample.startswith("12148")]
        return (
            pages
            + [replace(r, mode="low-resolution") for r in pages]
            + [Trial("audio", "kit-3", AUTO, mode="low-rate", panel="routing")]
        )
    if name == "ensemble-drums":
        return (
            [r for r in full() if r.sample.startswith(("kit-", "groove-", "ensemble-"))]
            + [Trial("audio", f"groove-{i}", AUTO, panel="drums") for i in [3, 4]]
            + [Trial("audio", "kit-3", AUTO, mode="low-rate", panel="routing")]
        )
    if name == "robustness":
        return [r for r in full() if r.sample == "melody-0" and r.converter == "ossia"]
    if name == "historical-regressions":
        return [Trial("omr", "12148_btv1b100758011_f" + n, "copisteria") for n in ["10", "21"]] + [
            Trial("audio", "beethoven-5-1-mobimml", PIANO)
        ]
    if name == "duet-tempo":
        studies = [f"{group}-{i}" for group in ("piano", "expression", "meter", "syncopation", "form", "melody")
                   for i in range(4)]
        recordings = ["Bach_BWV849-02", "Bartok_SZ080-03", "Chopin_Op010-04", "Ravel_JeuxDEau"]
        real = recordings + ["Beethoven_Op031No2-03", "Mozart_KV265"] + [f"kraisler-{i:02}" for i in range(1, 11)]
        return [
            Trial("midi", page, mode="performance", timing="duet", panel=name)
            for page in studies + real
        ] + [
            Trial("audio", page, PIANO, timing="duet", panel=name)
            for page in ["piano-1", "expression-1", "melody-0", "piano-3", *recordings]
        ]
    if name == "beat-meter":
        return [r for r in full() if r.timing in ("beat-this", "auto")]
    if name == "omr-preprocessing":
        return [
            Trial("omr", page, service, mode)
            for page in ("C010_0", "R165_1")
            for service in SERVICES
            for mode in ("original", "resize-2x", "low-resolution", "enhance", "enhance-x2")
        ]
    if name == "audio-pedal":
        return [Trial("audio", "pianovam-2024-first30", PIANO)] + [
            Trial("audio", f"kraisler-{n:02}", PIANO) for n in range(1, 11)
        ]
    raise ValueError(f"unknown specialist {name}")
