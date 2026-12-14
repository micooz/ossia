"""Local profile history. Only complete, verified runs can become baselines."""

import argparse
import json
import os
import re
import sys
from contextlib import contextmanager
from datetime import datetime
from hashlib import sha256
from html import escape
from pathlib import Path
from tempfile import NamedTemporaryFile
from urllib.parse import quote

import dashboard
from presentation import page
from samples import HISTORY_HOME, canonical, digest, load

HOME = HISTORY_HOME
SNAPSHOT = "snapshots/complete.json"


def fingerprint(value):
    return sha256(canonical(value).encode()).hexdigest()


def scope(name, route=None):
    result = f"{name}-{route}" if route else name
    if not re.fullmatch("[a-z0-9-]+", result):
        raise ValueError("invalid profile name")
    return result


def run_scope(suite):
    routes = suite["inventory"]["routes"]
    route = suite.get("route")
    if suite["name"] in ("daily", "full"):
        if len(routes) == 1:
            route = next(iter(routes))
        elif set(routes) != {"audio", "midi", "omr", "musicxml"} or route:
            raise ValueError("unexpected profile coverage")
    return scope(suite["name"], route)


def history_link(root, suite):
    if root.is_relative_to(HOME):
        return "../" * len(root.relative_to(HOME).parts) + "index.html?scope=" + run_scope(suite)
    return None


def atomic(path, content):
    encoded = content if isinstance(content, bytes) else content.encode()
    if path.is_file() and path.read_bytes() == encoded:
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    with NamedTemporaryFile(dir=path.parent, delete=False) as stream:
        temp = Path(stream.name)
        try:
            stream.write(encoded)
            stream.close()
            temp.replace(path)
        finally:
            temp.unlink(missing_ok=True)


@contextmanager
def locked():
    directory = HOME / "iterations"
    directory.mkdir(parents=True, exist_ok=True)
    with (directory / ".lock").open("a+b") as stream:
        if os.name == "nt":
            import msvcrt

            stream.seek(0)
            msvcrt.locking(stream.fileno(), msvcrt.LK_LOCK, 1)
        else:
            import fcntl

            fcntl.flock(stream, fcntl.LOCK_EX)
        yield


def catalog():
    path = HOME / "iterations/catalog.json"
    return load(path) if path.exists() else {}


def blob(checksum):
    if not re.fullmatch("[a-f0-9]{64}", checksum):
        raise ValueError("invalid snapshot hash")
    return HOME / "iterations/snapshots" / f"{checksum}.json"


def verified(checksum):
    path = blob(checksum)
    if digest(path) != checksum:
        raise ValueError(f"archived snapshot changed: {path}")
    return path


def selected(group, number):
    return next((run for run in group["runs"] if run["id"] == number), None)


def configure(args):
    """Resolve the run directory and freeze its comparison before preparing tasks."""
    name = scope(args.suite_name or args.profile or "daily", args.route)
    if not args.output:
        stamp = datetime.now().astimezone().strftime("%Y%m%d-%H%M%S-%f")
        args.output = HOME / "iterations" / name / "runs" / stamp
    root = args.output.resolve()
    if not root.is_relative_to(HOME) or args.baseline:
        return
    if args.resume:
        checksum = load(root / "suite.json").get("baseline")
        if checksum:
            args.baseline = verified(checksum)
    else:
        group = catalog().get(name)
        if group:
            args.baseline = verified(selected(group, group["baseline"])["snapshot"])


def compact(snapshot):
    rows = []
    seen = set()
    for row in snapshot["rows"]:
        identity = sha256(dashboard.key(row).encode()).hexdigest()
        if identity in seen:
            raise ValueError("duplicate snapshot rows")
        seen.add(identity)
        rows.append(
            {
                "key": identity,
                "index": row["index"],
                "detail": row.get("detail"),
                "controls": fingerprint(dashboard.controls(row)),
                "group": dashboard.group_key(row),
                "work": row["work"],
                "case": row["case"],
                "ok": row["ok"],
                "stage": row["stage"],
                "scores": row["scores"],
            }
        )
    return {"rows": rows, "checks": snapshot["checks"], "measured": snapshot["measured"]}


def view_path(name, number):
    return Path("iterations") / scope(name) / "reports" / f"{int(number)}.html"


def report_links(groups):
    """Include only navigation metadata in each offline report."""
    return {
        name: {
            "baseline": group["baseline"],
            "runs": [
                {
                    "id": run["id"],
                    "label": run["label"],
                    "time": run["time"],
                    "href": "../../../" + view_path(name, run["id"]).as_posix(),
                }
                for run in group["runs"]
            ],
        }
        for name, group in groups.items()
    }


def render(groups):
    """Regenerate views from validated snapshots without rewriting the published originals."""
    data = {}
    links = report_links(groups)
    for name, group in groups.items():
        runs = []
        for run in group["runs"]:
            snapshot = load(verified(run["snapshot"]))
            path = view_path(name, run["id"])
            root = quote(run["directory"]) + "/"
            original = quote(run["report"])
            view = {
                "scope": name,
                "reports": links,
                "id": run["id"],
                "time": run["time"],
                "label": run["label"],
                "prefix": "../../../" + original.rpartition("/")[0] + "/",
                "original": "../../../" + original,
            }
            content = dashboard.render(dict(snapshot, view=view), "../../../index.html?scope=" + name)
            atomic(HOME / path, content)
            runs.append(dict(run, href=path.as_posix(), prefix=root, originalHref=original, **compact(snapshot)))
        data[name] = dict(group, runs=runs)
    return page("iterations", data)


def save(groups):
    html = render(groups)
    atomic(HOME / "iterations/catalog.json", json.dumps(groups, ensure_ascii=False, indent=2) + "\n")
    for name, group in groups.items():
        latest = max(group["runs"], key=lambda run: (run["time"], run["id"]))
        url = "reports/" + view_path(name, latest["id"]).name
        original = escape("../../" + quote(latest["report"]))
        atomic(
            HOME / "iterations" / scope(name) / "latest.html",
            f'<!doctype html><meta charset="utf-8"><meta http-equiv="refresh" content="0;url={url}">'
            f'<a href="{url}">打开最新报告</a> <a href="{original}">原始报告</a>',
        )
    atomic(HOME / "index.html", html)


def pin(name, number):
    with locked():
        groups = catalog()
        if name not in groups or not selected(groups[name], number):
            raise ValueError(f"unknown iteration: {name} #{number}")
        groups[name]["baseline"] = number
        save(groups)


def validate(root):
    suite, state = load(root / "suite.json"), load(root / "state.json")
    if suite["version"] != 2 or state["status"] != "complete":
        raise ValueError("expected a completed profile")
    if fingerprint(suite) != state["suite_sha256"]:
        raise ValueError("execution plan changed")
    for task in suite["tasks"]:
        info = state["tasks"][task["id"]]
        if info["status"] not in ("passed", "measured-failures"):
            raise ValueError("unfinished task")
        path = (
            Path(info["log"])
            if task["kind"] == "check"
            else Path(info["directory"]) / ("report.json" if task["kind"] == "musicxml" else "results.json")
        )
        if digest(path) != info["result_sha256"]:
            raise ValueError("task result changed")
    dashboard.verify_retained(root, suite, state)
    snapshot = load(root / SNAPSHOT)
    inventory = suite["inventory"]
    if (
        snapshot["version"] != 2
        or snapshot["profile"] != suite["name"]
        or len(snapshot["rows"]) != inventory["cases"]
        or len(snapshot["checks"]) != inventory["checks"]
        or snapshot["inventory"]["routes"] != inventory["routes"]
    ):
        raise ValueError("snapshot does not match plan")
    return suite, state


def append(root, suite, state, snapshot_path, report, label):
    """Store the frozen comparison data independently of the original run directory."""
    name = run_scope(suite)
    directory = root.relative_to(HOME).as_posix()
    source = state["source"]
    content = snapshot_path.read_bytes()
    checksum = sha256(content).hexdigest()
    if snapshot_path == root / SNAPSHOT and checksum != state["published"][SNAPSHOT]:
        raise ValueError("published snapshot changed during import")
    completed = datetime.fromtimestamp((root / "state.json").stat().st_mtime).astimezone()
    with locked():
        groups = catalog()
        group = groups.setdefault(name, {"baseline": 1, "runs": []})
        runs = group["runs"]
        for old in runs:
            if old["directory"] == directory:
                if old["original"] != state["published"][SNAPSHOT]:
                    raise ValueError("registered run directory changed")
                save(groups)
                return name, old["id"]
        if blob(checksum).exists():
            verified(checksum)
        else:
            atomic(blob(checksum), content)
        number = len(runs) + 1
        runs.append(
            {
                "id": number,
                "label": label or "",
                "time": completed.isoformat(timespec="microseconds"),
                "directory": directory,
                "report": report.relative_to(HOME).as_posix(),
                "commit": source["commit"],
                "source": fingerprint(source),
                "wall": state.get("wall_seconds"),
                "original": state["published"][SNAPSHOT],
                "snapshot": checksum,
                "compared": suite.get("baseline"),
            }
        )
        save(groups)
        return name, number


def register(root, label=None):
    root = root.resolve()
    if not root.is_relative_to(HOME) or root == HOME:
        raise ValueError(f"iteration directories must be inside {HOME}")
    suite, state = validate(root)
    name, number = append(
        root, suite, state, root / SNAPSHOT, root / "report.html", label or suite.get("label")
    )
    print(f"{name} #{number} · {HOME / 'index.html'}")


def main():
    os.umask(0o077)
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="action", required=True)
    actions.add_parser("list")
    actions.add_parser("rebuild")
    promote = actions.add_parser("baseline")
    promote.add_argument("scope")
    promote.add_argument("number", type=int)
    archive = actions.add_parser("import")
    archive.add_argument("directory", type=Path)
    archive.add_argument("--label")
    args = parser.parse_args()
    if args.action == "import":
        register(args.directory, args.label)
    elif args.action == "baseline":
        pin(args.scope, args.number)
        print(f"Baseline: {args.scope} #{args.number}")
    elif args.action == "rebuild":
        with locked():
            groups = catalog()
            for group in groups.values():
                for run in group["runs"]:
                    dashboard.verify_preview(HOME / run["directory"], load(verified(run["snapshot"])))
            save(groups)
    else:
        for name, group in catalog().items():
            for run in group["runs"]:
                mark = "*" if run["id"] == group["baseline"] else " "
                print(
                    f"{mark} {name} #{run['id']} {run['time'][:19]} {run['label']} {HOME / run['directory']}"
                )


if __name__ == "__main__":
    try:
        main()
    except (OSError, KeyError, ValueError, RuntimeError) as error:
        sys.exit(str(error))
