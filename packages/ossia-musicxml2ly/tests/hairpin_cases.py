"""Verify the drawn hairpin endpoints and the playing voice independently."""

from pathlib import Path
import re
from tempfile import TemporaryDirectory
from engraving import position, render, source_position

import midi_check


# Zero-based noteheads in source order. The last head is the stop beat,
# or the last sounding note for a hairpin ending at the barline.
SPANS = {
    '24g': [(0, 4, '>', 'below')],
    '31a': [(32, 33, '<', 'below')],
    '31b': [(1, 1, '>', 'below')],
    '31d': [(4, 5, '<', 'below')],
    '33a': [(9, 11, '<', 'above'), (12, 14, '>', 'below')],
    '34b': [(40, 41, '<', 'above')],
    '43e': [(12, 14, '<', 'below')],
    'tuplet': [(0, 2, '<', 'below'), (4, 5, '>', 'below')],
    'cross': [(0, 3, '<', 'below'), (3, 5, '>', 'below')],
}
LAYOUT = r"""\layout {
  \context { \Voice
    \override Hairpin.output-attributes = #'((class . "hairpin"))
    \override NoteHead.output-attributes = #'((class . "head"))
  }
  \context { \Staff
    \override BarLine.output-attributes = #'((class . "bar"))
  }
}"""


def check_svg(prefix, root):
    # Transparent playback notes produce empty SVG groups.
    notes = sorted((n for n in root.findall(".//*[@class='head']") if len(n)), key=source_position)
    lines = sorted(root.findall(".//*[@class='hairpin']"), key=source_position)
    if len(lines) != len(SPANS[prefix]):
        raise AssertionError(f'{prefix}: expected {len(SPANS[prefix])} hairpins, got {len(lines)}')
    for hairpin, (first, last, direction, side) in zip(lines, SPANS[prefix]):
        left, y = position(hairpin)
        top, bottom = hairpin.findall('.//{*}line')
        right = left + float(top.get('x2'))
        start_gap, end_gap = (abs(float(top.get(key)) - float(bottom.get(key))) for key in ('y1', 'y2'))
        x1, note_y = position(notes[first])
        x2, _ = position(notes[last])
        if (start_gap == end_gap or (start_gap < end_gap) != (direction == '<')
                or (y < note_y) != (side == 'above')):
            raise AssertionError(f'{prefix}: wrong opening direction or staff side')
        # Dynamic glyphs shorten the line. The grace f takes about two staff
        # spaces. 31b starts inside a whole note and ends at the barline.
        if prefix == '31b':
            bar = max(position(node)[0] for node in root.findall(".//*[@class='bar']"))
            aligned = x1 < left < right and abs(bar - right) < 1
        elif prefix == 'tuplet' and first == 0:
            # Both endpoints are halfway through a triplet eighth.
            mid1 = (x1 + position(notes[first + 1])[0]) / 2
            mid2 = (x2 + position(notes[last + 1])[0]) / 2
            aligned = abs(left - mid1) < 0.2 and abs(right - mid2) < 0.2
        elif prefix == '34b':
            aligned = abs(left - x1) < 0.5 and x2 < right < position(notes[last + 1])[0]
            color = hairpin.find('.//*[@color]')
            channels = re.findall(r'[\d.]+(?=%)', color.get('color')) if color is not None else []
            if list(map(float, channels)) != [100, 0, 0, 100]:
                raise AssertionError('34b: missing red hairpin')
        else:
            aligned = abs(left - x1) < 2.5 and abs(right - x2) < 2.5
        if not aligned or left >= right:
            raise AssertionError(f'{prefix}: expected span near {x1}..{x2}, got {left}..{right}')


def velocities(path, parser):
    _, tracks = parser.parse(path.read_bytes())
    return [attacks for track in tracks if (attacks := [
        msg[2] for _, msg in track if msg[0] >> 4 == 9 and msg[2]
    ])]


def check_velocity(prefix, marked, plain):
    v = marked[0]
    if prefix == '24g':
        valid = len(v) == 5 and v[0] == plain[0][0] and v[-1] == plain[0][-1] and v[0] > v[1] > v[2] > v[3] > v[4]
    elif prefix == '31a':
        valid = v[32] < v[33] == v[34]
    elif prefix == '31b':
        valid = marked == plain
    elif prefix == '31d':
        valid = v[4:6] == plain[0][4:6] and v[4] < v[5]
    elif prefix == '33a':
        valid = v[9] < v[10] < v[11] == v[12] > v[13] > v[14] == v[15]
    elif prefix == '34b':
        valid = v[40] < v[41]
    elif prefix == '43e':
        lower = marked[1]
        valid = v == plain[0] and lower[0] < lower[1] < lower[2] == lower[3]
    elif prefix == 'tuplet':
        valid = v[0] == plain[0][0] < v[1] < v[2] < v[3] == v[4] > v[5]
    elif prefix == 'cross':
        valid = v[0] < v[1] < v[2] < v[3] > v[4] > v[5] and v[::3] == plain[0][::3] and v[5] == plain[0][5]
    if not valid:
        raise AssertionError(f'{prefix}: unexpected velocities {marked} vs {plain}')


def check(converter, lilypond_root, corpus, parser):
    for prefix in SPANS:
        if prefix in ('cross', 'tuplet'):
            name = 'cross-bar-hairpins.musicxml' if prefix == 'cross' else 'tuplet-hairpin.musicxml'
            source = Path(__file__).with_name('fixtures') / name
        else:
            source, = (corpus / 'xmlFiles').glob(f'{prefix}-*.musicxml')
        xml = source.read_text(encoding='utf-8')
        unmarked, removed = re.subn(r'<wedge\b[^>]*/>', '', xml)
        if removed < 2 * len(SPANS[prefix]):
            raise AssertionError(f'{prefix}: incomplete wedge removal')
        with TemporaryDirectory(prefix='ossia-hairpin-') as temp:
            work = Path(temp)
            for label, content in (('marked', xml), ('plain', unmarked)):
                root, conversion, engraving = render(converter, lilypond_root, work, label, content, LAYOUT)
                if b'<wedge>' in conversion:
                    raise AssertionError(f'{prefix}: unexpected wedge diagnostic {conversion!r}')
                if re.search(rb'warning:.*(crescendo|decrescendo|hairpin)', engraving, re.I):
                    raise AssertionError(f'{prefix}: {engraving!r}')
                if label == 'marked':
                    check_svg(prefix, root)
            marked, plain = work / 'marked.midi', work / 'plain.midi'
            if midi_check.from_midi(marked, parser)[0] != midi_check.from_midi(plain, parser)[0]:
                raise AssertionError(f'{prefix}: hairpin changed MIDI pitch, onset or duration')
            if prefix == 'tuplet':
                actual, tolerance = midi_check.from_midi(marked, parser)
                diff = midi_check.first_difference(midi_check.from_musicxml(source), actual, tolerance)
                if diff:
                    raise AssertionError(f'{prefix}: {diff}')
            check_velocity(prefix, velocities(marked, parser), velocities(plain, parser))
    print('Hairpin endpoints, directions, voice assignment, MIDI timing and velocity matched')
