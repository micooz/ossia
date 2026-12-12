"""Check visible note-to-note lines, cross-staff timing and lyric placement."""

from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET

from engraving import position, positions, render, source_position
import midi_check

LAYOUT = r"""\layout {
  \context { \Voice
    \override TrillSpanner.output-attributes = #'((class . "wave"))
    \override Glissando.output-attributes = #'((class . "gliss"))
    \override NoteHead.output-attributes = #'((class . "head"))
    \override TupletNumber.output-attributes = #'((class . "tuplet"))
    \override Beam.output-attributes = #'((class . "beam"))
  }
  \context { \Lyrics
    \override LyricExtender.output-attributes = #'((class . "extender"))
    \override LyricText.output-attributes = #'((class . "lyric"))
  }
}"""
COUNTS = {'33f': (1, 0), '99c': (2, 0), '33h': (0, 10), '33a': (2, 2),
          '34b': (2, 1), '34a': (0, 0), '34c': (1, 0)}


def gliss_style(grob):
    lines = grob.findall('.//{*}line')
    if len(lines) > 1:
        return 'wavy'
    dash = lines[0].get('stroke-dasharray')
    if not dash:
        return 'solid'
    return 'dotted' if float(dash.split(',')[0]) == 0 else 'dashed'


def check_lines(prefix, root):
    waves = sorted(root.findall(".//*[@class='wave']"), key=source_position)
    slides = root.findall(".//*[@class='gliss']")
    if (len(waves), len(slides)) != COUNTS[prefix]:
        raise AssertionError(f'{prefix}: found {len(waves)} waves and {len(slides)} slides')
    if prefix in ('33f', '99c'):
        heads = sorted(root.findall(".//*[@class='head']"), key=source_position)
        for i, wave in enumerate(waves):
            start, stop = (2, 6) if prefix == '33f' else (i, i + 1)
            x, y = position(heads[start])
            right, _ = position(heads[stop])
            # Each wave glyph is one staff space wide. A trill glyph has a
            # distinct outline and appears only at the start of 33f.
            points = sorted(positions(wave))
            shapes = {path.get('d') for path in wave.findall('.//{*}path')}
            if (len(shapes) != (2 if prefix == '33f' else 1)
                    or abs(points[0][0] - x) > 1 or abs(points[-1][0] + 1 - right) > 1
                    or any((py < y) != (prefix == '33f') for _, py in points)):
                raise AssertionError(f'{prefix}: unexpected trill at {points}, heads {x}..{right}')
    if prefix == '33h':
        styles = Counter(map(gliss_style, slides))
        labels = [t.text for slide in slides for t in slide.findall('.//{*}tspan')]
        if styles != dict(wavy=3, solid=3, dashed=2, dotted=2) or labels != ['text', 'text']:
            raise AssertionError(f'33h: incorrect styles or labels {styles}, {labels}')
    if prefix == '34b':
        for line in [*waves, *slides]:
            if not any(node.get('color', '').startswith('rgba(100.0000%, 0.0000%, 0.0000%')
                       for node in line.iter()):
                raise AssertionError('34b: missing red trill symbol, wave or glissando')


def check_staff(converter, lilypond_root, parser, work):
    source = Path(__file__).with_name('fixtures') / 'cross-staff-tuplet.musicxml'
    root, _, log = render(converter, lilypond_root, work, 'staff', source.read_text(), LAYOUT)
    heads = sorted(map(position, root.findall(".//*[@class='head']")))
    if (len(heads) != 5 or len(root.findall(".//*[@class='tuplet']")) != 1
            or len(root.findall(".//*[@class='beam']")) != 1 or b'cannot find context' in log
            or heads[1][1] - heads[2][1] < 4 or abs(heads[3][0] - heads[4][0]) > 0.1
            or abs(heads[2][1] - heads[3][1]) > 1.1):
        raise AssertionError(f'cross-staff triplet: {heads}, {log!r}')
    actual, tolerance = midi_check.from_midi(work / 'staff.midi', parser)
    diff = midi_check.first_difference(midi_check.from_musicxml(source), actual, tolerance)
    if diff:
        raise AssertionError(diff)


def check_lyrics(converter, lilypond_root, corpus, parser, work):
    for prefix, extenders, syllables in [('61b', 3, 18), ('61f', 1, 6), ('61k', 3, 4)]:
        source, = (corpus / 'xmlFiles').glob(f'{prefix}-*.musicxml')
        root, _, log = render(converter, lilypond_root, work, prefix, source.read_text(), LAYOUT)
        words = sorted(root.findall(".//*[@class='lyric']"), key=position)
        lines = root.findall(".//*[@class='extender']/{*}a/{*}g/{*}rect")
        if (len(words) != syllables or len(lines) != extenders or b'unterminated' in log
                or any(float(line.get('width')) <= 0 for line in lines)):
            raise AssertionError(f'{prefix}: {len(words)} lyrics, {len(lines)} extenders, {log!r}')
        if prefix == '61k':
            heads = sorted(map(position, root.findall(".//*[@class='head']")))
            for word, label, index in zip(words, ('AAA', 'bbb', 'CCC', 'eee'), (0, 2, 5, 8)):
                if (word.find('.//{*}tspan').text != label
                        or abs(position(word)[0] - heads[index][0]) > 2.5):
                    raise AssertionError(f'{prefix}: {label} misplaced')
        if prefix != '61f':  # Grace playback timing is outside the MIDI oracle.
            events, tolerance = midi_check.from_midi(work / f'{prefix}.midi', parser)
            diff = midi_check.first_difference(midi_check.from_musicxml(source), events, tolerance)
            if diff:
                raise AssertionError(f'{prefix}: {diff}')


def check(converter, lilypond_root, corpus, parser):
    with TemporaryDirectory(prefix='ossia-lines-') as temp:
        work = Path(temp)
        check_staff(converter, lilypond_root, parser, work)
        check_lyrics(converter, lilypond_root, corpus, parser, work)
        for prefix in COUNTS:
            source, = (corpus / 'xmlFiles').glob(f'{prefix}-*.musicxml')
            xml = ET.parse(source).getroot()
            marked = ET.tostring(xml, encoding='unicode')
            for parent in xml.iter():
                for child in list(parent):
                    if child.tag in ('wavy-line', 'glissando', 'slide'):
                        parent.remove(child)
            plain = ET.tostring(xml, encoding='unicode')
            notes = []
            for label, content in [('marked', marked), ('plain', plain)]:
                root, diagnostics, log = render(converter, lilypond_root, work, label, content, LAYOUT)
                if label == 'marked':
                    check_lines(prefix, root)
                    if (b'hidden endpoint' in diagnostics) != (prefix == '34a'):
                        raise AssertionError(f'{prefix}: {diagnostics!r}')
                    if b'unterminated trill' in log or b'cannot find start of' in log:
                        raise AssertionError(f'{prefix}: {log!r}')
                notes.append(midi_check.from_midi(work / f'{label}.midi', parser)[0])
            if not notes[0] or notes[0] != notes[1]:
                raise AssertionError(f'{prefix}: note lines changed MIDI pitch, onset or duration')
    print('Trill endpoints, slide styles, cross-staff tuplets, lyrics and MIDI timing matched')
