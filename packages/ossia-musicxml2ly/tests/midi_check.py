"""Note-event oracle for a small, deliberately scoped subset of the corpus."""

from collections import defaultdict, deque
from fractions import Fraction
import importlib.util
import re
import xml.etree.ElementTree as ET


CASES = {
    "01a-Pitches-Pitches.musicxml",
    "01b-Pitches-Intervals.musicxml",
    "01c-Pitches-NoVoiceElement.musicxml",
    "01e-Pitches-ParenthesizedAccidentals.musicxml",
    "02e-Rests-NoType.musicxml",
    "03a-Rhythm-Durations.musicxml",
    "03b-Rhythm-Backup.musicxml",
    "03c-Rhythm-DivisionChange.musicxml",
    "03e-Rhythm-SecondaryBeamBreaks.musicxml",
    "03f-Rhythm-Forward.musicxml",
    "23d-Tuplets-Nested.musicxml",
    "31a-Directions.musicxml",
    "31b-Directions-Order.musicxml",
    "31d-Directions-Compounds.musicxml",
    "33a-Spanners.musicxml",
    "33d-Spanners-OctaveShifts.musicxml",
    "33da-Spanners-OctaveShifts-before.musicxml",
    "33db-Spanners-OctaveShifts-after.musicxml",
    "33e-Spanners-OctaveShifts-InvalidSize.musicxml",
    "43e-Multistaff-ClefDynamics.musicxml",
    "72a-TransposingInstruments.musicxml",
    "72b-TransposingInstruments-Full.musicxml",
    "72c-TransposingInstruments-Change.musicxml",
    "72d-TransposingInstruments-scorePitch.musicxml",
    "73a-Percussion.musicxml",
}


def from_musicxml(path):
    """Extract pitch, onset and duration in quarter-note units for CASES only."""
    score = ET.parse(path).getroot()
    events = []
    semitones = dict(C=0, D=2, E=4, F=5, G=7, A=9, B=11)
    for part in score.findall("part"):
        start, divisions = Fraction(0), 1
        transpose = 0
        tied = {}
        for measure in part.findall("measure"):
            cursor = previous_attack = end = Fraction(0)
            for element in measure:
                if element.tag == "attributes":
                    divisions = int(element.findtext("divisions", str(divisions)))
                    change = element.find("transpose")
                    if change is not None:
                        transpose = int(change.findtext("chromatic", "0")) + 12 * int(
                            change.findtext("octave-change", "0")
                        )
                if element.tag not in ("note", "backup", "forward"):
                    continue
                duration = Fraction(element.findtext("duration")) / divisions
                if element.tag == "backup":
                    cursor -= duration
                    continue
                chord_member = element.find("chord") is not None
                onset = previous_attack if chord_member else cursor
                if element.tag == "note":
                    pitch = element.find("pitch")
                    # 73a has no MIDI drum assignments. Use the written staff
                    # positions as surrogate pitches and check every attack.
                    prefix = ""
                    if pitch is None:
                        pitch = element.find("unpitched")
                        prefix = "display-"
                    if pitch is not None:
                        number = (
                            12 * (int(pitch.findtext(prefix + "octave")) + 1)
                            + semitones[pitch.findtext(prefix + "step")]
                            + int(pitch.findtext("alter", "0"))
                            + (0 if prefix else transpose)
                        )
                        key = (element.findtext("staff"), element.findtext("voice"), number)
                        ties = {tie.get("type") for tie in element.findall("tie")}
                        if "stop" in ties:
                            index = tied.pop(key)
                            _, at, length = events[index]
                            if at + length != start + onset:
                                raise ValueError(f"{path}: gap in tied notes")
                            events[index] = number, at, length + duration
                        else:
                            index = len(events)
                            events.append((number, start + onset, duration))
                        if "start" in ties:
                            tied[key] = index
                    previous_attack = onset
                if not chord_member:
                    cursor += duration
                end = max(end, cursor, onset + duration)
            start += end
        if tied:
            raise ValueError(f"{path}: unfinished tie")
    if not events:
        raise ValueError(f"{path}: expected at least one pitched attack")
    return sorted(events)


def midi_enabled(source):
    """Enable MIDI on the one score produced for the selected basic fixtures."""
    # musicxml2ly provides a commented template. The Rust writer places its
    # single score before the top-level paper block; the score closes just
    # before that block. Refuse other shapes instead of guessing.
    template = r"(?m)^([ \t]*)% (\\midi \{ \\tempo 4 = \d+(?:\.\d+)? \})[ \t]*$"
    result, count = re.subn(template, r"\1\2", source)
    if count == 1:
        return result
    score = list(re.finditer(r"(?m)^\\score\s*\{", source))
    paper = re.search(r"(?m)^\\paper\b", source)
    if count == 0 and len(score) == 1 and paper:
        close = source.rfind("}", score[0].end(), paper.start())
        if close >= 0 and not source[close + 1 : paper.start()].strip():
            return source[:close] + "\n  \\midi {}\n" + source[close:]
    raise ValueError("unrecognized single-score output while enabling MIDI")


def load_parser(path):
    """Load the MIDI reader shipped by the selected LilyPond distribution."""
    spec = importlib.util.spec_from_file_location("lilypond_midi", path)
    if spec is None or spec.loader is None:
        raise ValueError(f"cannot load LilyPond MIDI reader from {path}")
    parser = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(parser)
    return parser


def from_midi(path, parser):
    (_, whole_note_ticks), tracks = parser.parse(path.read_bytes())
    quarter_note_ticks = whole_note_ticks // 4
    if quarter_note_ticks <= 0:
        raise ValueError("MIDI must use a quarter-note timebase")
    events = []
    for track in tracks:
        active = defaultdict(deque)
        for tick, message in track:
            status = message[0]
            if status >> 4 not in (8, 9):
                continue
            key = (status & 15, message[1])
            if status >> 4 == 9 and message[2] != 0:
                active[key].append(tick)
            elif not active[key]:
                raise ValueError("MIDI note release without a corresponding attack")
            else:
                onset = active[key].popleft()
                events.append(
                    (
                        key[1],
                        Fraction(onset, quarter_note_ticks),
                        Fraction(tick - onset, quarter_note_ticks),
                    )
                )
        if any(active.values()):
            raise ValueError("MIDI attack without a corresponding release")
    return sorted(events), Fraction(1, quarter_note_ticks)


def first_difference(expected, actual, tolerance):
    if len(expected) != len(actual):
        return f"expected {len(expected)} attacks; got {len(actual)}"
    for want, got in zip(expected, actual):
        if (
            want[0] != got[0]
            or abs(want[1] - got[1]) > tolerance
            or abs(want[2] - got[2]) > tolerance
        ):
            return f"expected (pitch, onset, duration) {want}; got {got}"
    return None
