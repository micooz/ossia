#!/usr/bin/env python3
"""Check staccato geometry, source selection and MIDI in generated piano voices."""

import argparse
from collections import Counter
from dataclasses import dataclass
from fractions import Fraction
from itertools import product
import json
from pathlib import Path
import subprocess
import tempfile

from selection import notes, render


@dataclass(frozen=True)
class Bar:
    """Expected attack at the start of a 4/4 bar, with an optional second voice."""

    above: bool
    pitches: tuple[int, ...]
    mark: str
    sibling: int | None = None
    line: int | None = None


def segmented_score():
    """Exercise previously generated sources independently of today's importer."""
    marks = [
        (r"\staccato", None), ("-.", None),
        (r"^\staccato", True), (r"_\staccato", False),
        (r"-\tweak direction #UP \staccato", True),
        (r"-\tweak direction #DOWN \staccato", False),
    ]
    lines = [r'\version "2.26.0"', r'\score { \new Staff {']
    bars = []
    for style, stem, chord, other, (mark, explicit) in product(
        ("One", "Two", "Three", "Four"), ("UP", "DOWN"), (False, True),
        ("s2", "s4 s4", "r2", "note"), marks,
    ):
        upper = style in ("One", "Three")
        head, pitches = ("c''", (72,)) if upper else ("e'", (64,))
        if chord:
            head, pitches = ("<c'' e''>", (72, 76)) if upper else ("<e' g'>", (64, 67))
        sibling = None
        if other == "note":
            other, sibling = ("c'2", 60) if upper else ("g''2", 79)
        # Visible rests keep the polyphonic style. Only skips leave a solo line.
        automatic = stem == "DOWN" if other in ("s2", "s4 s4") else upper
        lines.append(
            rf'<< \context Voice = "ossia-voice-main" {{ \voice{style} '
            rf'\once \override Stem.direction = #{stem} {head}2{mark} r2 }}'
        )
        bars.append(Bar(automatic if explicit is None else explicit, pitches, mark, sibling, len(lines)))
        partner = "Two" if upper else "One"
        lines.append(rf'\context Voice = "ossia-voice-other" {{ \voice{partner} {other} s2 }} >> \bar "|"')
    lines.append(r'} \layout {} }')
    return "\n".join(lines), bars


def import_score():
    """Send explicit and neutral dots through the shipping MusicXML worker."""
    measures = []
    bars = []
    for stem, chord, placement in product(("up", "down"), (False, True), (None, "above", "below")):
        attr = f' placement="{placement}"' if placement else ""
        member = f"""<note><chord/><pitch><step>E</step><octave>5</octave></pitch>
            <duration>2</duration><voice>1</voice><type>half</type><stem>{stem}</stem></note>""" if chord else ""
        measures.append(f"""<measure number="{len(bars) + 1}">
          <attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>
          <note><pitch><step>C</step><octave>5</octave></pitch>
            <duration>2</duration><voice>1</voice><type>half</type><stem>{stem}</stem>
            <notations><articulations><staccato{attr}/></articulations></notations></note>
          {member}
          <note><rest/><duration>2</duration><voice>1</voice><type>half</type></note>
          <backup><duration>4</duration></backup>
          <note print-object="no"><rest/><duration>4</duration><voice>2</voice><type>whole</type></note>
        </measure>""")
        # Require the portable attachment so the legacy renderer cannot mask
        # a lost direction in newly imported scores.
        prefix = {
            None: r"-\tweak direction #ly:script-interface::calc-direction ",
            "above": "^",
            "below": "_",
        }[placement]
        bars.append(Bar(stem == "down" if not placement else placement == "above",
                        (72, 76) if chord else (72,), prefix + r"\staccato"))
    xml = f"""<score-partwise version="4.0">
      <part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
      <part id="P1">{''.join(measures)}</part></score-partwise>"""
    return xml, bars


def expected_notes(bars):
    """Build a multiset of pitch, start and duration in quarter notes."""
    events = Counter()
    for index, bar in enumerate(bars):
        # The bundled engine shortens a staccato half note to half a quarter.
        for pitch in bar.pitches:
            events[pitch, 4 * index, Fraction(1, 2)] += 1
        if bar.sibling is not None:
            events[bar.sibling, 4 * index, 2] += 1
    return events


def audit(pages, source, bars):
    """Match every visible script to its attack and all its owning noteheads."""
    seen = set()
    errors = []
    for page in pages:
        visible = [obj for obj in page["objects"] if not obj["hitOnly"]]
        heads = {h["graphicId"]: h for h in visible if h["kind"] == "NoteHead"}
        for dot in visible:
            if dot["kind"] != "Script":
                continue
            owners = [heads[key] for key in dot["owners"] if key in heads]
            # Each 4/4 bar has a single attack, indexed in whole notes.
            onsets = {Fraction(h["note"]["numerator"], h["note"]["denominator"]) for h in owners}
            onset = onsets.pop() if len(onsets) == 1 else None
            if onset is None or onset.denominator != 1 or not 0 <= onset < len(bars):
                errors.append(f"invalid owners for script {dot['graphicId']}")
                continue
            index = int(onset)
            bar = bars[index]
            label = f"bar {index + 1}"
            if index in seen:
                errors.append(f"{label}: duplicate dot")
            seen.add(index)
            if tuple(sorted(h["note"]["pitch"] for h in owners)) != bar.pitches:
                errors.append(f"{label}: wrong noteheads")
            if bar.above:
                correct = all(dot["bbox"]["y1"] < h["bbox"]["y0"] for h in owners)
            else:
                correct = all(dot["bbox"]["y0"] > h["bbox"]["y1"] for h in owners)
            if not correct:
                errors.append(f"{label}: expected dot {'above' if bar.above else 'below'}")
            span = dot.get("span")
            selected = source[span["byteStart"]:span["byteEnd"]] if span else b""
            if (selected != bar.mark.encode()
                    or (bar.line is not None and span["start"]["line"] != bar.line)):
                errors.append(f"{label}: expected {bar.mark!r}, selected {selected!r}")
    errors.extend(f"bar {i + 1}: missing dot" for i in range(len(bars)) if i not in seen)
    return errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--desktop", required=True, type=Path)
    parser.add_argument("--playback-fixture", required=True, type=Path)
    parser.add_argument("--lilypond-bin", required=True, type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="ossia-staccato-") as tmp:
        folder = Path(tmp)
        xml, imported = import_score()
        (folder / "input.musicxml").write_text(xml, encoding="utf-8")
        subprocess.run([args.desktop.resolve(strict=True), "__musicxml_worker"],
                       cwd=folder, check=True, timeout=180)
        source, legacy = segmented_score()
        (folder / "legacy.ly").write_bytes(source.encode())
        failed = False
        for filename, bars in [("legacy.ly", legacy), ("converted.ly", imported)]:
            score = folder / filename
            result = render(args.playback_fixture, args.lilypond_bin.resolve().parent, score)
            if result.returncode:
                raise RuntimeError(result.stderr.decode(errors="replace"))
            pages = json.loads(result.stdout)["layout"]["pages"]
            errors = audit(pages, score.read_bytes(), bars)
            expected, actual = expected_notes(bars), notes(result.stdout)
            if expected != actual:
                errors.append(f"MIDI: missing {sum((expected - actual).values())}, "
                              f"unexpected {sum((actual - expected).values())}")
            print(f"{filename}: {len(bars)} dots, {sum(actual.values())} MIDI notes, {len(errors)} errors")
            for error in errors:
                print(error)
            failed |= bool(errors)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
