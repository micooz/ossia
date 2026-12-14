"""Compile selections to the existing isolated OMR, pipeline and converter runners."""

from collections import Counter, defaultdict
from hashlib import sha256
from pathlib import Path
import sys

from matrix import select, SPECIALISTS

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "synthetic"))
from studies import GROUPS as STUDY_GROUPS
from samples import BENCH, DATA, META, assess, Catalog, canonical, check_split, digest, load

from tasks import COMMON, MODELS, audio_tasks, musicxml_tasks, omr_tasks


def option(command, name, default=None):
    return command[command.index(name) + 1] if name in command else default


def commands(rows, root):
    buckets = defaultdict(list)
    observed = set()
    for row in rows:
        r = row["trial"]
        mode = r["mode"]
        proc = mode if mode in ("low-resolution", "resize-2x", "enhance", "enhance-x2") else "original"
        identity = [
            row["files"].get("input", row["files"].get("jpg"))["sha256"],
            r["model"],
            proc,
            r["converter"],
            row.get("midiNotation"),
            r["hint"],
            mode == "auto-disabled",
            mode == "low-rate",
        ]
        key = canonical(identity)
        if key in observed:
            raise ValueError(f"duplicate execution: {row['id']}")
        observed.add(key)
        row["id"] = "-".join(filter(None, [row["id"], mode, r["timing"], "hint" if r["hint"] else ""]))
        buckets[
            r["route"],
            r["model"],
            proc,
            r["converter"],
            mode == "auto-disabled",
            r["route"] == "audio" and row["group"] in ("pianovam", "kraisler"),
        ].append(row)
    for (route, model, mode, converter, disabled, pedal), batch in buckets.items():
        name = "-".join(
            filter(
                None,
                [route, model, mode, converter, "disabled" if disabled else "", "pedal" if pedal else ""],
            )
        )
        path = root / "plan" / f"{name}.json"
        task = dict(id=name, kind="omr" if route == "omr" else "pipeline", route=route, cases=str(path))
        if route == "omr":
            files = {}
            for row in batch:
                for f in row["files"].values():
                    files[f["path"]] = dict(f, bytes=(DATA / f["path"]).stat().st_size)
                row["files"] = {k: v["path"] for k, v in row["files"].items()}
            catalog = root / "plan" / f"{name}-catalog.json"
            task["catalog"] = dict(files=list(files.values()))
            task["manifest"] = dict(
                cases=batch, dataset_manifest_sha256=sha256(canonical(task["catalog"]).encode()).hexdigest()
            )
            cmd = [
                "benchmarks/cases/omr/run.py",
                "--service",
                model,
                "--models",
                MODELS[model],
                "--cases-manifest",
                str(path),
                "--catalog",
                str(catalog),
                "--output",
                "{output}",
                "--input-mode",
                "low-resolution" if mode.startswith("enhance") else mode,
            ]
            if model == "audiveris":
                cmd += ["--tessdata", MODELS["--tessdata"]]
            if mode.startswith("enhance"):
                cmd += [
                    "--enhance-dir",
                    MODELS["--enhance-dir"],
                    "--enhance-model",
                    "fp32" if mode == "enhance-x2" else "x4-fp32",
                ]
        else:
            task["manifest"] = batch
            cmd = [
                "benchmarks/cases/run.py",
                "--manifest",
                str(path),
                "--data-dir",
                str(DATA),
                "--output-dir",
                "{output}",
            ]
            if model:
                cmd += ["--audio-service", model, "--audio-model-dir", MODELS[model]]
            if pedal:
                cmd += ["--pedal-reference", "key-release"]
            timing = {row["trial"]["timing"] for row in batch}
            if timing.intersection({"beat-this", "auto"}) and not disabled:
                cmd += ["--beat-model-dir", MODELS["--beat-model-dir"]]
            if "duet" in timing:
                cmd += ["--duet-model-dir", MODELS["--duet-model-dir"]]
        task["command"] = ["{python}", *cmd, *COMMON, "--converter", converter]
        yield task


def freeze(suite, resume):
    for task in suite["tasks"]:
        if "manifest" not in task:
            continue
        for key, path in [("manifest", task["cases"]), ("catalog", option(task["command"], "--catalog"))]:
            if key not in task:
                continue
            data = canonical(task[key])
            if resume:
                if Path(path).read_text() != data:
                    raise ValueError(f"plan changed: {path}")
            else:
                Path(path).parent.mkdir(parents=True, exist_ok=True)
                with Path(path).open("x") as f:
                    f.write(data)


def compile_suite(profile, name, route, root):
    label = name or profile
    if name == "omr-models":
        tasks = list(omr_tasks())
    elif name == "audio-models":
        tasks = list(audio_tasks())
    elif name == "musicxml-corpus":
        tasks = [
            dict(
                kind="check",
                route="musicxml",
                id=name,
                command=[
                    "{python}",
                    "packages/ossia-musicxml2ly/tests/run.py",
                    "--converter",
                    str(BENCH.parent / "target/debug/ossia-musicxml2ly"),
                    "--lilypond-root",
                    "{engine}",
                    "--output",
                    "{output}",
                ],
            )
        ]
    else:
        trials = [t for t in select(profile, name) if not route or t.route == route]
        rows = []
        if trials:
            studies = [t.sample for t in trials if t.sample.rpartition("-")[0] in STUDY_GROUPS]
            catalog = Catalog(any(s.endswith("-3") for s in studies), bool(studies))
            policy = load(META / "training.json")
            rows = [catalog.resolve(t) for t in trials]
            check_split(rows)
            for row in rows:
                row["cohort"] = assess(row, policy, bool(name))
                for f in row["files"].values():
                    file = (DATA / f["path"]).resolve()
                    if not file.is_relative_to(DATA.resolve()) or digest(file) != f["sha256"]:
                        raise ValueError(f"input integrity error: {file}")
        tasks = list(commands(rows, root))
        if not name and route in (None, "musicxml"):
            tasks.extend(musicxml_tasks())
    if route:
        tasks = [t for t in tasks if t["route"] == route]
    if not tasks:
        raise ValueError("no cases for selected route")
    return dict(version=2, name=label, description="Local conversion quality", tasks=tasks, summaries=[])


def inventory(suite, context, runner):
    counts = Counter()
    groups = Counter()
    inputs = set()
    works = set()
    missing = set()
    models = set()
    seconds = 0
    for t in suite["tasks"]:
        cmd = runner.resolve_command(t["command"], dict(context, output="/unused"))
        for flag in [
            "--models",
            "--enhance-dir",
            "--audio-model-dir",
            "--beat-model-dir",
            "--duet-model-dir",
            "--tessdata",
        ]:
            if flag in cmd:
                path = option(cmd, flag)
                models.add(path)
                if not Path(path).is_dir():
                    missing.add(path)
        if t["kind"] == "check":
            if t["id"] == "musicxml-corpus":
                baseline = load(BENCH.parent / "packages/ossia-musicxml2ly/tests/baseline.json")
                t["fixtures_per_converter"] = {k: len(v) for k, v in baseline["results"].items()}
                seconds += 2 * sum(t["fixtures_per_converter"].values())
            seconds += 6
            continue
        if t["kind"] == "musicxml":
            paths = runner.musicxml_fixtures(t)
            counts["musicxml"] += 2 * len(paths)
            groups["fixtures"] += 2 * len(paths)
            inputs.update(digest(p) for p in paths)
            works.update(p.stem for p in paths)
            seconds += len(paths)
            continue
        manifest = t["manifest"] if "manifest" in t else load(Path(t["cases"]))
        items = manifest if isinstance(manifest, list) else manifest["cases"]
        images = t["kind"] == "omr"
        if images:
            cat = t.get("catalog") or load(Path(option(cmd, "--catalog", BENCH / "dataset/manifest.json")))
            hashes = {f["path"]: f["sha256"] for f in cat["files"]}
        for c in items:
            if t.get("selected_cases") and c["id"] not in t["selected_cases"]:
                continue
            route = "omr" if images else "audio" if "modelService" in c else "midi"
            if images:
                h = hashes[c["files"]["jpg"] if "files" in c else f"score-images/collabscore/{c['id']}.jpg"]
            else:
                h = c["files"]["input"]["sha256"]
            counts[route] += 1
            inputs.add(h)
            visual = {} if images else c["files"].get("reference_visual", {})
            works.add(c.get("work") or visual.get("sha256") or h)
            groups[c.get("cohort", "unclassified")] += 1
            # Coarse prepared-machine costs by route, irrespective of measured success.
            timing = c.get("midiNotation", {}).get("beatSource")
            if images:
                seconds += 60 if "--enhance-dir" in cmd else 16
            elif route == "midi":
                if c.get("group") in ("asap", "human-performance"):
                    seconds += 85 if timing == "beat-this" else 35
                else:
                    seconds += 12 if timing == "beat-this" else 5
            elif c.get("group") == "studies":
                seconds += 14 if c["modelService"] == "dettato" else 9
            else:
                seconds += 24
    return dict(
        configurations=len(suite["tasks"]),
        budget_seconds={"daily": 600, "full": 3600}.get(suite["name"]) if len(counts) == 4 else None,
        cases=sum(counts.values()),
        routes=dict(counts),
        inputs=len(inputs),
        work_groups=len(works),
        cohorts=dict(groups),
        check_fixtures={
            t["id"]: t["fixtures_per_converter"] for t in suite["tasks"] if "fixtures_per_converter" in t
        },
        checks=sum(t["kind"] == "check" for t in suite["tasks"]),
        estimated_seconds=seconds,
        models=sorted(models),
        missing=sorted(missing),
    )


def add_arguments(p):
    p.add_argument("--suite", type=Path, help="custom v1 execution manifest")
    p.add_argument("--profile", choices=("daily", "full", "specialist"))
    p.add_argument("--suite-name", choices=SPECIALISTS)
    p.add_argument("--route", choices=("omr", "audio", "midi", "musicxml"))
    p.add_argument("--baseline", type=Path, help="completed profile snapshot to compare")


def prepare(args, root, context, runner):
    """Preflight exactly the requested subset, including a count-only plan without study banks."""
    if args.suite:
        if args.baseline:
            raise ValueError("baseline comparisons require a profile")
        return runner.load_suite(args.suite)
    profile = args.profile or "daily"
    try:
        suite = compile_suite(profile, args.suite_name, args.route, root)
    except FileNotFoundError as error:
        if not args.plan or profile not in ("daily", "full"):
            raise
        counts = Counter(t.route for t in select(profile) if not args.route or args.route == t.route)
        xml = args.route in (None, "musicxml")
        if xml:
            counts["musicxml"] = sum(
                runner.expected_count(t) for t in musicxml_tasks() if t["kind"] == "musicxml"
            )
        return dict(
            name=profile,
            inventory=dict(
                cases=sum(counts.values()),
                routes=counts,
                checks=int(xml),
                missing=[error.filename],
                ready=False,
            ),
        )
    info = inventory(suite, context, runner)
    if info["missing"] and not args.plan:
        raise ValueError(f"missing resources: {info['missing']}")
    suite["inventory"] = info
    if args.baseline:
        snapshot = load(args.baseline)
        if snapshot.get("version") != 2 or len(snapshot["rows"]) != snapshot["inventory"]["cases"]:
            raise ValueError("invalid or incomplete profile baseline")
        suite["baseline"] = digest(args.baseline)
    return suite
