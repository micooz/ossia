"""Archive the complete dashboard inputs and prepare per-case comparison data."""

import datetime
import json
import os
import re
import tempfile
from pathlib import Path

from panels import SECTIONS

SCORERS = {
    "omr": ("midi_reader_sha256",),
    "midi": ("metrics_sha256",),
    "musicxml": ("audit_sha256", "runner_sha256"),
    "piano": ("audio_metrics_sha256",),
    "muscriptor": ("audio_metrics_sha256",),
}


def read_summaries(root):
    """Read exactly the summaries used by the current dashboard."""
    summaries = {}

    def load(source):
        if source not in summaries:
            summaries[source] = json.loads((root / source).read_text(encoding="utf-8"))
        return summaries[source]

    for _, _, get_panels in SECTIONS:
        get_panels(load)
    return summaries


def panel_data(summaries):
    """Build the data needed for comparing two archived runs in the report."""
    origins = {}
    for source in summaries.values():
        for run in source.get("runs", [source]):
            cases = run["cases"]
            totals = run.get("totals", run)
            requested = totals.get("requested", totals.get("cases"))
            if isinstance(requested, list):
                requested = len(requested)
            if not cases or (requested is not None and requested != len(cases)):
                raise ValueError("Snapshot contains an incomplete benchmark run")
            if totals.get("attempted", len(cases)) != len(cases):
                raise ValueError("Snapshot contains unattempted cases")
            if any(case.get("status") not in {"ok", "error"} and "convert_exit" not in case
                   for case in cases):
                raise ValueError("Snapshot contains cases without a terminal result")
            origins.update((id(case), {**run, **run.get("provenance", {})}) for case in cases)

    results = {}
    for anchor, _, get_panels in SECTIONS:
        for i, panel in enumerate(get_panels(summaries.__getitem__), 1):
            if not panel.rows or any(not cases for cases in panel.rows.values()):
                raise ValueError(f"Snapshot has an empty panel or route: {panel.title}")
            results[f"{anchor}-{i}"] = {
                label: [case_data(anchor, panel, case, origins[id(case)]) for case in cases]
                for label, cases in panel.rows.items()
            }
    return results


def case_data(section, panel, case, origin):
    key = panel.key(case)
    settings = [case.get(name) for name in ("midiNotation", "audioOptions", "modelService", "pedal_reference_policy", "author_frame_reference_sha256")]
    if any(source.endswith('/converter-routes.json') for source in panel.sources):
        converter = origin.get('converter') if section == 'omr' else origin.get('musicxml_converter')
        settings.append(converter)
        if not converter:
            key = None
    if section == "omr":
        image = case.get("enhanced_input_sha256") or case.get("derived_input_sha256")
        key = (key, image) if key and image else None
        settings += [origin.get(name) for name in ("service", "converter", "input_mode", "enhancement_revision")]
    if section == "piano" and "cases/audio/mobimml-piano/report/synthetic.json" in panel.sources:
        audio_hash = (case.get("input_sha256") or {}).get("input")
        key = (key, audio_hash) if key and audio_hash else None

    scorers = [origin.get(name) for name in SCORERS[section]]
    if section == "omr":
        playback = case.get("playback", {})
        rescored = playback.get("rescore", {})
        retry = case.get("retry", {})
        scorers[0] = rescored.get("metrics_sha256") or retry.get("midi_reader_sha256") or scorers[0]
        if any(source in ("cases/omr/report/synthetic.json", "cases/omr/report/real.json") for source in panel.sources):
            scorers.append(origin.get("structure_scorer_sha256"))
    recognition_scorer = origin.get("scorer_sha256") if section == "omr" else None
    identity = json.dumps([key, settings], sort_keys=True) if key else None
    return {
        "key": identity,
        "scorer": scorers if all(scorers) else None,
        "recognitionScorer": recognition_scorer,
        "coverage": [bool(metric(case)) for _, metric in panel.coverage],
        "scores": [metric(case) for _, metric in panel.scores],
    }


def save_run(directory, name, summaries):
    """Save a named snapshot once, retaining the source summaries and their provenance."""
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_-]{0,79}", name):
        raise ValueError("Run name must contain 1–80 ASCII letters, digits, hyphens or underscores")
    panel_data(summaries)
    path = directory / f"{name}.json"
    data = {
        "schema_version": 1,
        "captured_at": datetime.datetime.now().astimezone().isoformat(timespec="seconds"),
        "summaries": summaries,
    }
    directory.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=directory, delete=False) as stream:
        temporary = Path(stream.name)
        try:
            json.dump(data, stream, ensure_ascii=False, allow_nan=False)
            stream.close()
            # Publish a complete file without overwriting an existing run name.
            os.link(temporary, path)
        finally:
            temporary.unlink()
    return path


def archived_runs(directory):
    """Read named snapshots for the browser's two run selectors."""
    results = []
    for path in sorted(directory.glob("*.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        if data.get("schema_version") != 1:
            raise ValueError(f"Unsupported benchmark snapshot version: {path}")
        results.append({"name": path.stem, "capturedAt": data["captured_at"],
                        "panels": panel_data(data["summaries"])})
    return sorted(results, key=lambda item: (item["capturedAt"], item["name"]), reverse=True)
