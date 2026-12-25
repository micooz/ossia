#!/usr/bin/env python3
"""Check imported symbols and playback against selected MusicXML cases."""

from pathlib import Path
import re
import subprocess
import xml.etree.ElementTree as ET
from tempfile import TemporaryDirectory

from engraving import position, render
import hairpin_cases
import note_line_cases
import semantic_cases
import midi_check
import run


def check(converter, lilypond_root, corpus):
    parser = midi_check.load_parser(lilypond_root / f'share/lilypond/{run.LILYPOND_VERSION}/python/midi.py')
    check_parallel_cursors(converter, lilypond_root, parser)
    check_short_part(converter, lilypond_root, parser)
    check_notation(converter, lilypond_root, corpus)
    check_staff_transposition(converter, lilypond_root, parser)
    check_octave_lines(converter, lilypond_root, corpus, parser)
    hairpin_cases.check(converter, lilypond_root, corpus, parser)
    note_line_cases.check(converter, lilypond_root, corpus, parser)
    semantic_cases.check(converter, lilypond_root, corpus, parser)
    inputs = {
        '11h-TimeSignatures-SenzaMisura.musicxml': ('\\cadenzaOn', '\\mark \\markup "X"'),
        '71a-Chordnames.musicxml': ('Cmaj7(add♯11)', 'B7(♯5)(add♯9)'),
        '71c-ChordsFrets.musicxml': ('\\fret-diagram-terse', 'o;3;2;o;1;o;'),
    }
    for name, expected in inputs.items():
        with TemporaryDirectory(prefix='ossia-notation-case-') as temp:
            work = Path(temp)
            source = corpus / 'xmlFiles' / name
            input_file = work / 'input.musicxml'
            input_file.write_bytes(source.read_bytes())
            output = work / 'score.ly'
            subprocess.run([converter, input_file, output], cwd=work, check=True, capture_output=True)
            text = output.read_text(encoding='utf-8')
            for token in expected:
                if token not in text:
                    raise AssertionError(f'{name}: missing {token!r}')
            result, detail = run.semantics(lilypond_root / 'bin/lilypond', work, output,
                                           work / 'midi.log', parser)
            if result != 'matched':
                raise AssertionError(f'{name}: MIDI {result}: {detail}')
    for name in ('45g-Repeats-NotEnded.musicxml', '45h-Repeats-Partial.musicxml'):
        with TemporaryDirectory(prefix='ossia-repeat-case-') as temp:
            output = Path(temp) / 'score.ly'
            subprocess.run([converter, corpus / 'xmlFiles' / name, output], check=True, capture_output=True)
            if '\\bar ".|:"' not in output.read_text(encoding='utf-8'):
                raise AssertionError(f'{name}: missing open repeat barline')
    # The corpus slur example crosses voices. Removing only its slur marks
    # must not change the rendered MIDI event stream.
    name = '33c-Spanners-Slurs.musicxml'
    source = (corpus / 'xmlFiles' / name).read_text(encoding='utf-8')
    plain, removed = re.subn(r'<slur\b[^>]*/>', '', source)
    if not removed:
        raise AssertionError(f'{name}: expected slur marks')
    with TemporaryDirectory(prefix='ossia-slur-midi-') as temp:
        work = Path(temp)
        results = []
        for label, content in (('slurs', source), ('plain', plain)):
            xml = work / f'{label}.musicxml'
            xml.write_text(content, encoding='utf-8')
            output = work / f'{label}.ly'
            subprocess.run([converter, xml, output], cwd=work, check=True, capture_output=True)
            text = output.read_text(encoding='utf-8')
            if label == 'slurs' and 'Note_performer' not in text:
                raise AssertionError(f'{name}: expected cross-voice slur')
            output.write_text(midi_check.midi_enabled(text), encoding='utf-8')
            subprocess.run([lilypond_root / 'bin/lilypond', '-dno-print-pages',
                            '-o', work / label, output], cwd=work, check=True, capture_output=True)
            results.append(midi_check.from_midi(work / f'{label}.midi', parser)[0])
        if not results[0] or results[0] != results[1]:
            raise AssertionError(f'{name}: slurs changed MIDI note events')
    print('Cross-voice corpus slurs preserve MIDI note events')
    print('Free meter, chord symbols, fret diagrams, MIDI and open repeat bars matched')


def check_notation(converter, lilypond_root, corpus):
    tokens = {
        '24c': (r'\afterGrace',),
        '24d': (
            r"\afterGrace { e'' 2 } { g'' 16 } \grace",
            r"\afterGrace { e'' 2 } { \set stemRightBeamCount = #2 g'' 16 [ "
            r"\set stemLeftBeamCount = #2 a'' 16 ] }",
        ),
        '24g': (
            r"\grace { <>_\> \set stemRightBeamCount = #2 g'' 16 [ \f",
            r"d'' 16 ] <>\! }",
            r"<>\p c'' 4",
        ),
        '31d': (r'\mark \markup "12"', r'<>^\markup "bis"'),
        '32a': (r'\trill', r'\turn', r'\reverseturn', r'\prall', r'\mordent', r'\accent',
                r'\staccatissimo', r'\tenuto', r'\upbow', r'\downbow', r'\snappizzicato'),
        '32b': (),
        '33f': (r'\afterGrace', r'\startTrillSpan', r'\stopTrillSpan'),
        '74a': (r'\new FiguredBass \figuremode', '<3>', '<1+ 3- 5!>', '<[6]>', '<5/ 127-/>'),
    }
    printed = {'22b': ('hidden', 'hidden notes,', 'no staff lines'), '33i': tuple('ABCDE')}
    for prefix in sorted(tokens.keys() | printed.keys()):
        source, = (corpus / 'xmlFiles').glob(f'{prefix}-*.musicxml')
        with TemporaryDirectory(prefix='ossia-notation-') as temp:
            work = Path(temp)
            output = work / 'score.ly'
            subprocess.run([converter, source, output], cwd=work, check=True, capture_output=True)
            text = ' '.join(output.read_text(encoding='utf-8').split())
            expected = tokens.get(prefix, ())
            if prefix == '32b':
                expected = tuple(item.text for item in ET.parse(source).iter('words'))
            for token in expected:
                if token not in text:
                    raise AssertionError(f'{source.name}: missing {token!r}')
            if prefix in printed:
                subprocess.run([lilypond_root / 'bin/lilypond', '--svg', output],
                               cwd=work, check=True, capture_output=True)
                labels = {node.text for svg in work.glob('score*.svg')
                          for node in ET.parse(svg).iter() if node.tag.endswith('}tspan')}
                for label in printed[prefix]:
                    if label not in labels:
                        raise AssertionError(f'{source.name}: missing printed lyric {label!r}')
    print('Grace notes, dynamic placement, ornaments, directions, figures and printed lyrics matched')


def check_staff_transposition(converter, lilypond_root, parser):
    """A printed octave line crosses a bar and an upper-staff transposition change."""
    xml = """<score-partwise><part-list><score-part id="P1"><part-name>Music</part-name>
        </score-part></part-list><part id="P1"><measure number="1">
        <attributes><divisions>1</divisions><time><beats>2</beats><beat-type>4</beat-type></time><staves>2</staves>
        <transpose number="1"><chromatic>-2</chromatic></transpose>
        <transpose number="2"><chromatic>0</chromatic><octave-change>-1</octave-change></transpose></attributes>
        <direction><direction-type><octave-shift type="down"/></direction-type><staff>1</staff></direction>
        <note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration><staff>1</staff></note>
        <attributes><transpose number="1"><chromatic>0</chromatic></transpose></attributes>
        <note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration><staff>1</staff></note>
        <backup><duration>2</duration></backup>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><staff>2</staff></note>
        </measure><measure number="2">
        <direction><direction-type><octave-shift type="continue"/></direction-type><staff>1</staff></direction>
        <note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration><staff>1</staff></note>
        <direction><direction-type><octave-shift type="stop"/></direction-type><staff>1</staff></direction>
        <note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration><staff>1</staff></note>
        <backup><duration>2</duration></backup>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><staff>2</staff></note>
        </measure></part></score-partwise>"""
    with TemporaryDirectory(prefix='ossia-transposition-') as temp:
        work = Path(temp)
        source = work / 'input.musicxml'
        source.write_text(xml, encoding='utf-8')
        output = work / 'staff.ly'
        subprocess.run([converter, source, output], cwd=work, check=True, capture_output=True)
        text = output.read_text(encoding='utf-8')
        upper, lower = ' '.join(text.split()).split(r'\new Staff = ')[1:]
        if (r"\ottava #1 d'' 4 d'' 4" not in upper
                or r"e'' 4 \ottava #0 f' 4" not in upper
                or upper.count(r'\ottava') != 2 or r'\ottava' in lower):
            raise AssertionError(f'wrong staff or endpoints for octave line: {text}')
        output.write_text(midi_check.midi_enabled(text), encoding='utf-8')
        subprocess.run([lilypond_root / 'bin/lilypond', '-dno-print-pages', output],
                       cwd=work, check=True, capture_output=True)
        events, tolerance = midi_check.from_midi(work / 'staff.midi', parser)
        expected = [(48, 0, 2), (48, 2, 2), (65, 3, 1), (72, 0, 1), (74, 1, 1), (76, 2, 1)]
        difference = midi_check.first_difference(expected, events, tolerance)
        if difference:
            raise AssertionError(f'staff transposition: {difference}')
    print('Cross-bar octave line, staff transposition and mid-measure reset matched')


def octave_brackets(svg):
    """Read the spans in the single-system 33d cases, in one-based note order."""
    def position(group):
        transform = group.attrib['transform']
        return tuple(map(float, transform.removeprefix('translate(').removesuffix(')').split(',')))

    root = ET.parse(svg)
    heads = sorted(position(node.find('.//*[@transform]')) for node in root.findall(".//*[@class='head']"))
    spans = []
    for bracket in root.findall(".//*[@class='ottava']"):
        label = int(bracket.find('.//{*}tspan').text)
        left, top = position(bracket.find('.//*[@transform]'))
        dash = bracket.find('.//*[@stroke-dasharray]/..')
        right = position(dash)[0] + float(dash.find('{*}line').attrib['x2'])
        covered = [i for i, (x, _) in enumerate(heads, 1) if left <= x <= right]
        if not covered:
            raise AssertionError(f'{svg.name}: empty octave bracket')
        spans.append((covered, label if top < heads[covered[0] - 1][1] else -label))
    return sorted(spans)


def check_octave_lines(converter, lilypond_root, corpus, parser):
    # Tag the actual grobs so noteheads and dashed brackets can be measured
    # independently of their order in LilyPond's SVG.
    layout = r"""\layout {
        \context { \Voice \override NoteHead.output-attributes = #'((class . "head")) }
        \context { \Staff \override OttavaBracket.output-attributes = #'((class . "ottava")) }
    }"""
    expected = [([3], 15), ([4, 5], -15), ([6, 7], 8), ([8, 9], -8)]
    for prefix in ('33d', '33da', '33db', '33e'):
        source, = (corpus / 'xmlFiles').glob(f'{prefix}-*.musicxml')
        xml = source.read_text(encoding='utf-8')
        plain = re.sub(r'<direction>\s*<direction-type>\s*<octave-shift\b.*?</direction>', '', xml, flags=re.S)
        with TemporaryDirectory(prefix='ossia-ottava-') as temp:
            work = Path(temp)
            results = []
            for label, content in (('lines', xml), ('plain', plain)):
                path = work / f'{label}.musicxml'
                path.write_text(content, encoding='utf-8')
                output = work / f'{label}.ly'
                converted = subprocess.run([converter, path, output], cwd=work, check=True, capture_output=True)
                if converted.stderr.count(b'<octave-shift>') != int(label == 'lines' and prefix == '33e'):
                    raise AssertionError(f'{source.name}: unexpected diagnostics {converted.stderr!r}')
                text = midi_check.midi_enabled(output.read_text(encoding='utf-8'))
                output.write_text(text.replace(r'\midi {}', layout + r'\midi {}'), encoding='utf-8')
                subprocess.run([lilypond_root / 'bin/lilypond', '--svg', output],
                               cwd=work, check=True, capture_output=True)
                brackets = octave_brackets(work / f'{label}.svg')
                if brackets != (expected if label == 'lines' and prefix != '33e' else []):
                    raise AssertionError(f'{source.name}/{label}: unexpected octave lines {brackets}')
                results.append(midi_check.from_midi(work / f'{label}.midi', parser)[0])
            if not results[0] or results[0] != results[1]:
                raise AssertionError(f'{source.name}: octave lines changed MIDI note events')
    print('Octave line directions, printed endpoints, invalid sizes and MIDI matched')


def check_parallel_cursors(converter, lilypond_root, parser):
    source = Path(__file__).parent / 'fixtures/parallel-cursors.musicxml'
    layout = r'''\layout {
      \context { \Voice \override NoteHead.output-attributes = #'((class . "head")) }
    }'''
    with TemporaryDirectory(prefix='ossia-cursors-') as temp:
        work = Path(temp)
        root, _, log = render(converter, lilypond_root, work, 'cursors',
                              source.read_text(encoding='utf-8'), layout)
        expected = midi_check.from_musicxml(source)
        heads = sorted(position(node)[0] for node in root.findall(".//*[@class='head']"))
        if len(heads) != len(expected):
            raise AssertionError(f'{source.name}: missing or duplicated noteheads')
        # The chord in bar two and the two independent voices in bar three
        # each share a column. Every other attack has its own column.
        shared = [i for i, (a, b) in enumerate(zip(heads, heads[1:])) if abs(a - b) < 0.1]
        if shared != [3, 7]:
            raise AssertionError(f'{source.name}: misaligned noteheads at {heads}')
        events, tolerance = midi_check.from_midi(work / 'cursors.midi', parser)
        diff = midi_check.first_difference(expected, events, tolerance)
        if diff:
            raise AssertionError(f'{source.name}: {diff}')
        if b'warning:' in log or b'error:' in log:
            raise AssertionError(f'{source.name}: {log!r}')
    print('Parallel voices, cursor gaps and subsequent measure onsets matched')


def check_short_part(converter, lilypond_root, parser):
    source = Path(__file__).parent / 'fixtures/short-part.musicxml'
    layout = r'''\layout {
      \context { \Voice \override NoteHead.output-attributes = #'((class . "head")) }
      \context { \Lyrics \override LyricText.output-attributes = #'((class . "word")) }
    }'''
    with TemporaryDirectory(prefix='ossia-short-part-') as temp:
        work = Path(temp)
        root, _, log = render(converter, lilypond_root, work, 'short',
                              source.read_text(encoding='utf-8'), layout)
        expected = sorted((pitch, bar * 3, length) for bar, pair in enumerate(
            [(74, 48), (76, 47), (77, 45), (79, 43)])
            for pitch, length in zip(pair, ([3, 1.5, 2, 3][bar], 3)))
        events, tolerance = midi_check.from_midi(work / 'short.midi', parser)
        diff = midi_check.first_difference(expected, events, tolerance)
        if diff:
            raise AssertionError(f'{source.name}: {diff}')
        heads = sorted(position(n)[0] for n in root.findall(".//*[@class='head']"))
        words = sorted(position(n)[0] for n in root.findall(".//*[@class='word']"))
        if (len(heads) != 8 or len(words) != 2 or abs(words[-1] - heads[-1]) > 2
                or any(abs(a - b) > 0.1 for a, b in zip(heads[::2], heads[1::2]))
                or b'warning:' in log or b'error:' in log):
            raise AssertionError(f'{source.name}: heads={heads}, lyrics={words}, {log!r}')
    print('Short parts retain note lengths, shared barlines and lyric positions')
