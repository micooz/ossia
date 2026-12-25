"""Compare written notation with the independently specified playback events."""

from pathlib import Path
from tempfile import TemporaryDirectory
import re
import xml.etree.ElementTree as ET

from engraving import position, render, source_position
import midi_check

LAYOUT = r"""\layout {
  \context { \Staff \override TimeSignature.output-attributes = #'((class . "meter")) }
  \context { \Voice
    \override NoteHead.output-attributes = #'((class . "head"))
    \override Rest.output-attributes = #'((class . "rest"))
    \override Tie.output-attributes = #'((class . "tie"))
    \override LaissezVibrerTie.output-attributes = #'((class . "ring"))
  }
}"""


def visible(svg, kind):
    # LilyPond keeps empty groups for transparent noteheads.
    return [node for node in svg.findall(f'.//*[@class="{kind}"]')
            if node.find('.//{*}path') is not None]


def check_tie_positions(svg):
    # From left to right: the two voices, the barline respelling, and
    # three successive arpeggio attacks leading to a single chord.
    columns = [position(node)[0] for node in sorted(visible(svg, 'head'), key=source_position)]
    arcs = sorted(visible(svg, 'tie'), key=position)
    for arc, (first, last) in zip(arcs, [(0, 4), (3, 8), (9, 12), (10, 13), (11, 14)], strict=True):
        x, _ = position(arc)
        curve = arc.find('.//{*}path').get('d')
        end = float(re.search(r'C[^L]+? ([-.0-9]+) [-.0-9]+L', curve)[1])
        if abs(x - columns[first]) > 0.1 or abs(x + end - columns[last]) > 1.6:
            raise AssertionError(f'wrong tie endpoints {x}, {x + end} in {columns}')


def check(converter, lilypond_root, corpus, parser):
    files = corpus / 'xmlFiles'
    original = (Path(__file__).parent / 'fixtures/34e-No-Spacing.musicxml').read_text()
    # A chord can mix a hidden sounding head and a visible ringing one.
    mixed = original.replace('</note>', '''</note>
      <note><chord/><pitch><step>F</step><octave>4</octave></pitch><duration>2</duration>
        <type>quarter</type><notations><tied type="let-ring"/></notations></note>''', 1)
    # A sounding tie with matching graphic endpoints must not draw a second arc.
    both = ET.fromstring(original)
    first, second = both.findall('./part/measure/note')[:2]
    second.remove(second.find('rest'))
    second.insert(0, first.find('pitch'))
    for note, kind in ((first, 'start'), (second, 'stop')):
        note.set('print-object', 'yes')
        note.insert(2, ET.Element('tie', type=kind))
        ET.SubElement(ET.SubElement(note, 'notations'), 'tied', type=kind)
    inputs = {
        '11i': (next(files.glob('11i-*.musicxml')).read_text(), {'meter': 6}),
        '33k': (next(files.glob('33k-*.musicxml')).read_text(), {'tie': 5, 'ring': 1, 'head': 16}),
        '34e': (original, {'head': 1, 'rest': 1}),
        'spaced': (original.replace(' print-spacing="no"', ''), {'head': 1, 'rest': 1}),
        'mixed': (mixed, {'head': 2, 'ring': 1}),
        'both': (ET.tostring(both, encoding='unicode'), {'tie': 1, 'head': 3}),
    }
    with TemporaryDirectory(prefix='ossia-semantics-') as folder:
        work = Path(folder)
        heads = {}
        for label, (xml, counts) in inputs.items():
            svg, _, log = render(converter, lilypond_root, work, label, xml, LAYOUT)
            events, tick = midi_check.from_midi(work / f'{label}.midi', parser)
            expected = midi_check.from_musicxml(work / f'{label}.musicxml')
            diff = midi_check.first_difference(expected, events, tick)
            if diff:
                raise AssertionError(f'{label} MIDI: {diff}')
            if b'warning:' in log or b'error:' in log:
                raise AssertionError(log.decode())
            for kind, count in counts.items():
                nodes = visible(svg, kind)
                if len(nodes) != count:
                    raise AssertionError(f'{label}: expected {count} {kind}, got {len(nodes)}')
            if label == '11i':
                meters = sorted(visible(svg, 'meter'), key=position)
                glyphs = [len(m.findall('.//{*}path')) for m in meters]
                if glyphs != [6, 4, 8, 5, 5, 4] or not meters[1].findall('.//{*}rect'):
                    raise AssertionError(f'wrong alternate meter symbols: {glyphs}')
            if label == '33k':
                check_tie_positions(svg)
            if label in ('34e', 'spaced'):
                heads[label] = position(visible(svg, 'head')[0])[0]
        if heads['34e'] >= heads['spaced']:
            raise AssertionError(f'print-spacing did not remove hidden note spacing: {heads}')
    print('Alternate meters, graphic and sounding ties, hidden heads and MIDI matched')
