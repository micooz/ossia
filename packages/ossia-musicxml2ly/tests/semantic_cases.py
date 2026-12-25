"""Compare written notation with the independently specified playback events."""

from pathlib import Path
from tempfile import TemporaryDirectory

from engraving import position, render
import midi_check

LAYOUT = r"""\layout {
  \context { \Staff \override TimeSignature.output-attributes = #'((class . "meter")) }
  \context { \Voice
    \override NoteHead.output-attributes = #'((class . "head"))
    \override Rest.output-attributes = #'((class . "rest"))
  }
}"""


def visible(svg, kind):
    # LilyPond keeps empty groups for transparent noteheads.
    return [node for node in svg.findall(f'.//*[@class="{kind}"]')
            if node.find('.//{*}path') is not None]


def check(converter, lilypond_root, corpus, parser):
    files = corpus / 'xmlFiles'
    original = (Path(__file__).parent / 'fixtures/34e-No-Spacing.musicxml').read_text()
    inputs = {
        '11i': (next(files.glob('11i-*.musicxml')).read_text(), {'meter': 6}),
        '34e': (original, {'head': 1, 'rest': 1}),
        'spaced': (original.replace(' print-spacing="no"', ''), {'head': 1, 'rest': 1}),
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
            if label in ('34e', 'spaced'):
                heads[label] = position(visible(svg, 'head')[0])[0]
        if heads['34e'] >= heads['spaced']:
            raise AssertionError(f'print-spacing did not remove hidden note spacing: {heads}')
    print('Alternate meters, hidden heads and MIDI matched')
