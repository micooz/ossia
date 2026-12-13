"""Time local manual piano score repairs and summarize independently reviewed work."""

import argparse
from collections import Counter
import json
import math
from pathlib import Path
import re
from statistics import median
import time

from beat_quality import digest


ACTIONS = ("meter", "bar", "duration", "move", "pitch", "add", "remove", "voice", "bulk", "other")
TRANSITIONS = {
    "new": {"start": "running"},
    "running": {"pause": "paused", "abandon": "abandoned", "finish": "pending"},
    "paused": {"resume": "running", "abandon": "abandoned"},
    "pending": {"accept": "accepted", "reject": "rejected"},
}


def identity(label):
    """Require a short, pseudonymous operator label."""
    if not isinstance(label, str) or not re.fullmatch(r"[a-z0-9_-]{1,32}", label):
        raise ValueError("use a lowercase operator code, up to 32 characters")
    return label


def binding(bars, run, case_id):
    """Bind the measured input to a verified desktop LilyPond artifact and score denominators."""
    if not case_id or Path(case_id).name != case_id or case_id == "..":
        raise ValueError("invalid case id")
    result = run / "results.json"
    desktop = json.loads(result.read_bytes())
    [case] = [r for r in desktop["cases"] if r["id"] == case_id]
    [score] = [r for r in json.loads(bars.read_bytes())["cases"] if r["id"] == case_id]
    source = run / case_id / "output.ly"
    if ("failure" in score or case["status"] != "ok"
            or ("desktop_sha256" in score and score["desktop_sha256"] != digest(result))
            or case["midiNotation"] != {"engine": "ossia", "beatSource": "beat-this"}
            or any(case["input_sha256"][k] != score["input_sha256"][k] for k in ("input", "reference_visual"))
            or digest(source) != case["artifact_sha256"]["output.ly"]):
        raise ValueError("expected a scored case and matching desktop input, reference and output")
    route = {k: desktop[k] for k in ("cli_sha256", "engine_manifest_sha256", "musicxml_converter",
                                     "beat_model_sha256")}
    return dict(case=case_id, bars_sha256=digest(bars), desktop_sha256=digest(result),
                source_sha256=digest(source), route=route, prediction_sha256=score["prediction_sha256"],
                input_sha256=score["input_sha256"], notes=score["ordered"]["reference_notes"],
                bars=score["ordered"]["reference_bars"])


def replay(session, trial):
    """Validate the entire event sequence and sum only closed active intervals."""
    editor = identity(session["editor"])
    state, previous, seconds, actions = "new", 0, 0, {}
    for event in session["events"]:
        at, op = event["at"], event["op"]
        if type(at) not in (int, float) or not math.isfinite(at) or at < previous:
            raise ValueError("invalid or decreasing clock")
        if op not in TRANSITIONS.get(state, {}):
            raise ValueError(f"cannot {op} while {state}")
        if state == "running":
            seconds += at - previous
        if op == "finish":
            actions = event.get("actions")
            if (not seconds or not isinstance(actions, dict) or not actions
                    or any(k not in ACTIONS or type(v) is not int or v < 0 for k, v in actions.items())):
                raise ValueError("finish requires positive active time and nonnegative action counts")
            if digest(trial / "work.ly") != event["final_sha256"]:
                raise ValueError("edited score changed after finish")
        if op in ("accept", "reject") and identity(event.get("reviewer")) == editor:
            raise ValueError("another operator must review this score")
        state = TRANSITIONS[state][op]
        previous = at
    if state == "new":
        raise ValueError("empty trial")
    return state, seconds, actions


def begin(trial, bars, run, case_id, editor, at):
    """Create a new trial with a private working copy of the product output."""
    info = binding(bars, run, case_id)
    session = dict(binding=info, editor=editor, events=[dict(at=at, op="start")])
    replay(session, trial)
    trial.mkdir(parents=True, mode=0o700)
    content = (run / case_id / "output.ly").read_bytes()
    (trial / "work.ly").write_bytes(content)
    if digest(trial / "work.ly") != info["source_sha256"]:
        raise ValueError("source changed during copy")
    (trial / "session.json").write_text(json.dumps(session, indent=2) + "\n")


def record(trial, op, at, **fields):
    """Persist a valid transition without overwriting an existing edited score."""
    file = trial / "session.json"
    session = json.loads(file.read_bytes())
    if op == "finish":
        fields["final_sha256"] = digest(trial / "work.ly")
    session["events"].append(dict(at=at, op=op, **fields))
    state, seconds, _ = replay(session, trial)
    tmp = trial / "session.tmp"
    with tmp.open("x") as stream:
        json.dump(session, stream, indent=2)
        stream.write("\n")
    tmp.replace(file)
    return dict(state=state, closed_active_seconds=seconds)


def summarize(bars, runs, trials):
    """Report coverage of all attempts and normalized medians over accepted attempts."""
    sources = {}
    for run in runs:
        folders = [run] if (run / "results.json").is_file() else [f.parent for f in run.glob("*/results.json")]
        if not folders:
            raise ValueError(f"missing desktop results under {run}")
        for folder in folders:
            sources[digest(folder / "results.json")] = folder
    states, actions = Counter(), Counter()
    seen, accepted, observations = set(), set(), []
    cases = json.loads(bars.read_bytes())["cases"]
    abandoned = 0
    route = None
    for trial in sorted(trials.iterdir()):
        if not trial.is_dir():
            continue
        session = json.loads((trial / "session.json").read_bytes())
        info = session["binding"]
        run = sources.get(info["desktop_sha256"])
        if run is None or info != binding(bars, run, info["case"]):
            raise ValueError(f"unverified desktop or bar report in {trial}")
        if route is not None and route != info["route"]:
            raise ValueError("mixed desktop routes or model versions")
        route = info["route"]
        key = info["case"], session["editor"]
        if key in seen:
            raise ValueError(f"duplicate editor and case in {trial}")
        seen.add(key)
        state, seconds, counts = replay(session, trial)
        states[state] += 1
        if state == "abandoned":
            abandoned += seconds
        if state == "accepted":
            actions.update(counts)
            accepted.add(info["case"])
            observations.append(dict(seconds_per_bar=seconds / info["bars"],
                                     seconds_per_100_notes=seconds * 100 / info["notes"],
                                     actions_per_100_notes=sum(counts.values()) * 100 / info["notes"]))
    result = dict(selected_cases=len(cases), eligible_cases=sum("failure" not in c for c in cases),
                  attempted_cases=len({case for case, _ in seen}), accepted_cases=len(accepted),
                  editors=len({editor for _, editor in seen}), states=states, accepted_actions=actions,
                  abandoned_seconds=abandoned, bars_sha256=digest(bars), route=route)
    for key in ("seconds_per_bar", "seconds_per_100_notes", "actions_per_100_notes"):
        result["median_" + key] = median(row[key] for row in observations) if observations else None
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="op", required=True)
    start = commands.add_parser("start")
    start.add_argument("trial", type=Path)
    start.add_argument("--bars", type=Path, required=True)
    start.add_argument("--run-dir", type=Path, required=True)
    start.add_argument("--case", required=True)
    start.add_argument("--editor", required=True)
    for op in ("pause", "resume", "abandon", "finish", "accept", "reject"):
        command = commands.add_parser(op)
        command.add_argument("trial", type=Path)
        if op == "finish":
            for key in ACTIONS:
                command.add_argument("--" + key, type=int)
        if op in ("accept", "reject"):
            command.add_argument("--reviewer", required=True)
    report = commands.add_parser("summary")
    report.add_argument("trials", type=Path)
    report.add_argument("--bars", type=Path, required=True)
    report.add_argument("--run-dir", type=Path, required=True, action="append")
    args = parser.parse_args()
    if args.op == "start":
        begin(args.trial, args.bars, args.run_dir, args.case, args.editor, time.time())
        print(args.trial / "work.ly")
    elif args.op == "summary":
        print(json.dumps(summarize(args.bars, args.run_dir, args.trials), indent=2))
    else:
        fields = {}
        if args.op == "finish":
            fields["actions"] = {k: v for k, v in vars(args).items() if k in ACTIONS and v is not None}
        if args.op in ("accept", "reject"):
            fields["reviewer"] = args.reviewer
        print(json.dumps(record(args.trial, args.op, time.time(), **fields)))


if __name__ == "__main__":
    main()
