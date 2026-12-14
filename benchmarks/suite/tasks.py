"""Pinned runtime resources, fixed converter checks and model-specific corpora."""

from matrix import AUTO, PIANO, SERVICES, SMALL
from samples import BENCH, load

COMMON = ["--cli", "{cli}", "--engine", "{engine}", "--static", "{static}", "--port", "{port}"]
MUSCRIPTOR = "{models}/audio/muscriptor/814800ba90dd65ea13d4af84814ad51c820a9a0a"
MODELS = {
    "copisteria": "{models}/omr/copisteria/935a273ac188f733af745639a741adaaa180b118",
    "homr": "{models}/omr/homr/509-v1",
    "audiveris": "{models}/omr/audiveris/5.11.0",
    "--tessdata": "{models}/omr/tessdata",
    "--enhance-dir": "{models}/omr/realesrgan/b87499df2d33499ec1af6e6478d803c09223a519",
    "--beat-model-dir": "{models}/audio/beat-this/9279159bf762d06d5155e609c7b69d9cbc24c0ee",
    "--duet-model-dir": "{models}/audio/duet/epoch83-v1",
    PIANO: "{models}/audio/mobimml-piano/909c172ce0fc045c2953644aa7b9c85a7d428447",
    AUTO: "{models}/audio/dettato/2fccf1bf9e2532fc44fcf69f7bda63e921dde6c1",
    **{f"muscriptor-{v}": f"{MUSCRIPTOR}/{v}" for v in ("small-fp32", "medium-fp16", "medium-fp8")},
}


def musicxml_tasks():
    base = "benchmarks/cases/musicxml"
    runtime = ["--desktop", "{cli}", "--lilypond-bin", "{engine}/bin"]
    command = [
        "{python}",
        f"{base}/run.py",
        *runtime,
        "--output",
        "{output}/results.json",
        "--report",
        "{output}/report.json",
        "--check",
    ]
    fixtures = [f"{base}/fixtures/debussy-f{n}-forward.musicxml" for n in (10, 21)]
    yield dict(id="musicxml", route="musicxml", kind="musicxml", command=command)
    yield dict(
        id="musicxml-playback",
        route="musicxml",
        kind="check",
        command=["{python}", f"{base}/check_playback.py", *runtime],
    )
    yield dict(
        id="musicxml-complex-time",
        route="musicxml",
        kind="musicxml",
        fixtures=fixtures,
        command=[*command, "--only-inputs", *fixtures],
    )


def omr_tasks():
    def scan(name, service, mode="original", *, manifest="omr/cases", catalog=None, data=None, selected=()):
        cases = f"benchmarks/cases/{manifest}.json"
        cmd = [
            "{python}",
            "benchmarks/cases/omr/run.py",
            "--service",
            service,
            "--models",
            MODELS[service],
            *COMMON,
            "--input-mode",
            mode,
            "--output",
            "{output}",
        ]
        if service == "audiveris":
            cmd += ["--tessdata", MODELS["--tessdata"]]
        if catalog:
            cmd += ["--cases-manifest", cases, "--catalog", "benchmarks/dataset/" + catalog]
        if data:
            cmd += ["--data", "benchmarks/dataset/" + data]
        task = dict(id=name + "-ossia", route="omr", kind="omr", cases=cases)
        if selected:
            task["selected_cases"] = list(selected)
            cmd += ["--enhance-dir", MODELS["--enhance-dir"], "--enhance-model", "x4-fp32"]
            for case in selected:
                cmd += ["--case", case]
        return dict(task, command=[*cmd, "--converter", "ossia"])

    for mode in ("original", "resize-2x"):
        for service in SERVICES:
            yield scan(f"scan-{mode}-{service}", service, mode)
    for service in SERVICES:
        yield scan(
            f"openscore-{service}",
            service,
            manifest="omr/openscore/cases",
            catalog="metadata/openscore/catalog.json",
        )
    yield scan(
        "openscore-audiveris-2x",
        "audiveris",
        "resize-2x",
        manifest="omr/openscore/cases",
        catalog="metadata/openscore/catalog.json",
    )
    for variant in ("page", "blur"):
        yield scan(
            f"synthetic-omr-{variant}",
            "copisteria",
            manifest=f"generated/synthetic-development/omr-{variant}",
            catalog="data/benchmark/synthetic-development/omr-catalog.json",
            data="data/benchmark/synthetic-development",
        )
    for mode in ("original", "low-resolution"):
        yield scan(
            f"debussy-{mode}",
            "copisteria",
            mode,
            manifest="generated/debussy/omr-cases",
            catalog="data/benchmark/debussy/omr-catalog.json",
            data="data/benchmark/debussy",
        )
    for service in SERVICES:
        yield scan(
            f"scan-x4-{service}", service, "low-resolution", selected=("C010_0", "C035_0", "C307_0", "R165_1")
        )


def audio_tasks():
    """Derive service and timing dependencies from the audio corpus itself."""

    def audio(name, manifest, *, pedal=False):
        cases = f"benchmarks/cases/{manifest}.json"
        rows = load(BENCH.parent / cases)
        services = {r["modelService"] for r in rows}
        if len(services) != 1:
            raise ValueError(f"expected one audio service in {cases}")
        service = services.pop()
        data = "benchmarks/dataset/data"
        if manifest.startswith("generated/synthetic-development/"):
            data += "/benchmark/synthetic-development"
        cmd = [
            "{python}",
            "benchmarks/cases/run.py",
            "--manifest",
            cases,
            "--data-dir",
            data,
            "--output-dir",
            "{output}",
            *COMMON,
        ]
        options = [r.get("midiNotation", {}) for r in rows]
        if any(o.get("beatSource") in ("beat-this", "auto") for o in options):
            cmd += ["--beat-model-dir", MODELS["--beat-model-dir"]]
        if any(o.get("engine") == "duet" for o in options):
            cmd += ["--duet-model-dir", MODELS["--duet-model-dir"]]
        cmd += ["--audio-service", service, "--audio-model-dir", MODELS[service]]
        if pedal:
            cmd += ["--pedal-reference", "key-release"]
        return dict(
            id=name + "-ossia",
            route="audio",
            kind="pipeline",
            cases=cases,
            command=[*cmd, "--converter", "ossia"],
        )

    yield audio("piano-grid", "audio/mobimml-piano/corpus-expanded")
    yield audio("piano-models", "audio/mobimml-piano/corpus-expanded-models")
    yield audio("piano-synthetic", f"generated/synthetic-development/audio-{PIANO}")
    yield audio("piano-pianovam", "generated/pianovam/corpus", pedal=True)
    yield audio("piano-kraisler", "real/benchmark-kraisler-audio-expanded", pedal=True)
    guitar = "audio/muscriptor/corpus-guitarset"
    yield audio("guitar-small-conditioned", guitar)
    yield audio("guitar-small-unconditioned", guitar + "-unconditioned")
    for variant in ("medium-fp16", "medium-fp8"):
        yield audio("guitar-" + variant, guitar + "-" + variant)
    for variant in ("small-fp32", "medium-fp16", "medium-fp8"):
        for timing in ("", "-beat"):
            suffix = "" if variant == "small-fp32" else "-" + variant
            yield audio(f"urmp-{variant}{timing}", f"audio/muscriptor/corpus-expanded{suffix}{timing}")
    yield audio("muscriptor-synthetic", f"generated/synthetic-development/audio-{SMALL}")
    yield audio("guitar-beat", guitar + "-beat")
