"""Check an exported MusicXML file against its source and a fresh product import."""

from collections import Counter, defaultdict
import json
from pathlib import Path
import shutil
import subprocess

from audit import ly_hygiene, parse_ly, parse_xml, xml_hygiene
from metrics import compare_pedal, read_midi

PROBE = Path(__file__).resolve().parents[3] / "packages/ossia-ly2xml/resources"


def sounding_notes(notes):
    """Join contiguous ties within a voice before comparing sounding durations."""
    pending = defaultdict(list)
    result = Counter()
    for pitch, onset, duration, voice, staff, tied in sorted(notes, key=lambda n: n[1]):
        key = pitch, voice, staff
        previous = pending.get((*key, onset))
        start = previous.pop() if previous else onset
        end = onset + duration
        if tied:
            pending[(*key, end)].append(start)
        else:
            result[pitch, start, end - start] += 1
    if any(pending.values()):
        raise ValueError("unresolved tie in notation")
    if not result:
        raise ValueError("no pitched notes in notation")
    return result


def extract(directory, engine):
    probe = directory / "probe"
    probe.mkdir()
    for name in ("extract.ily", "tablature.ily"):
        shutil.copyfile(PROBE / name, probe / name)
    shutil.copyfile(directory / "score.ly", probe / "score.ly")
    (probe / "probe.ly").write_text('\\version "2.26.0"\n\\include "extract.ily"\n\\include "score.ly"\n')
    with (probe / "probe.log").open("wb") as log:
        subprocess.run([engine / "bin/lilypond", "-dno-print-pages", "probe.ly"], cwd=probe,
                       stdout=log, stderr=subprocess.STDOUT, timeout=180, check=True)
    return probe / "notation.jsonl"


def grid(path):
    events = [json.loads(line) for line in path.read_text().splitlines()]
    if any(event[0] == "reject" for event in events):
        raise ValueError("notation probe rejected score")
    measures = [(event[2], event[4]) for event in events if event[0] == "grid"]
    if not measures:
        raise ValueError("missing measure grid")
    return measures


def compare(source, xml, imported, before, after):
    original, _, _, slurs = parse_ly(source, resolve_grace_ties=True)
    exported, _, _, xml_slurs = parse_xml(xml, qualify_voices=True, resolve_grace_ties=True)
    recovered, _, _, recovered_slurs = parse_ly(imported, resolve_grace_ties=True)
    src_h = ly_hygiene(source)
    xml_h = xml_hygiene(xml)
    rec_h = ly_hygiene(imported)
    notes = sounding_notes(original)
    xml_visible_meters = xml_h["all_meters"] - xml_h["hidden_meters"]
    hidden_meters_ok = (
        not (src_h["hidden_meters"] & xml_visible_meters)
        and not (src_h["visible_meters"] & xml_h["hidden_meters"])
        and all(
            t in xml_h["hidden_meters"] or t in rec_h["hidden_meters"]
            for t in src_h["hidden_meters"]
        )
    )
    rest_positions_ok = all(
        xml_h["rest_positions"][key] >= count
        for key, count in src_h["rest_positions"].items()
    )
    checks = {
        "xml_notes": notes == sounding_notes(exported),
        "reimport_notes": notes == sounding_notes(recovered),
        "midi_notes": bool(before["notes"]) and Counter(before["notes"]) == Counter(after["notes"]),
        "measure_grid": grid(source) == grid(imported),
        "slur_endpoints": slurs is not None and slurs == xml_slurs == recovered_slurs,
        "rest_stems_absent": xml_h["rest_stems"] == 0,
        "empty_voice_forwards_absent": xml_h["empty_voice_forwards"] == 0,
        "non_dyadic_voice_forwards_absent": xml_h["non_dyadic_voice_forwards"] == 0,
        "visible_dynamics": src_h["visible_dynamics"] == xml_h["dynamics"],
        "hidden_meters": hidden_meters_ok,
        "rest_positions": rest_positions_ok,
    }
    result = {
        "checks": checks,
        "notes": sum(notes.values()),
        "playback_notes": len(before["notes"]),
        "export_hygiene": {
            "xml_bytes": Path(xml).stat().st_size,
            "rest_stems": xml_h["rest_stems"],
            "empty_voice_forwards": xml_h["empty_voice_forwards"],
            "non_dyadic_voice_forwards": xml_h["non_dyadic_voice_forwards"],
            "source_visible_dynamics": sum(src_h["visible_dynamics"].values()),
            "xml_dynamics": sum(xml_h["dynamics"].values()),
            "hidden_meters_source": len(src_h["hidden_meters"]),
            "hidden_meters_xml": len(xml_h["hidden_meters"]),
            "rest_positions_source": sum(src_h["rest_positions"].values()),
            "rest_positions_xml": sum(xml_h["rest_positions"].values()),
        },
    }
    if before["pedal"] or after["pedal"]:
        result["pedal_roundtrip"] = compare_pedal(before["pedal"], after["pedal"])
        checks["pedal"] = result["pedal_roundtrip"]["exact"]
    result["status"] = "ok" if all(checks.values()) else "mismatch"
    return result


def check(directory, engine, playback, import_score, export):
    target = directory / "reimport"
    target.mkdir()
    xml = directory / "final.musicxml"
    document = import_score(xml, target)
    export(document, target, "ly", "score.ly")
    export(document, target, "midi", "playback.mid")
    return compare(extract(directory, engine), xml, extract(target, engine),
                   playback, read_midi(target / "playback.mid"))
