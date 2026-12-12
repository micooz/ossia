#!/usr/bin/env python3
"""Check imported symbols and playback against selected MusicXML cases."""

from pathlib import Path
import re
import subprocess
import xml.etree.ElementTree as ET
from tempfile import TemporaryDirectory

import midi_check
import run


def check(converter, lilypond_root, corpus):
    parser = midi_check.load_parser(lilypond_root / 'share/lilypond/2.26.0/python/midi.py')
    check_notation(converter, lilypond_root, corpus)
    check_staff_transposition(converter, lilypond_root, parser)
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
        '24d': (r"\afterGrace { e'' 2 } { g'' 16 } \grace", r"\afterGrace { e'' 2 } { g'' 16 a'' 16 }"),
        '24g': (r"\grace { g'' 16 \f }", r"<>\p c'' 4"),
        '31d': (r'\mark \markup "12"', r'<>^\markup "bis"'),
        '32a': (r'\trill', r'\turn', r'\reverseturn', r'\prall', r'\mordent', r'\accent',
                r'\staccatissimo', r'\tenuto', r'\upbow', r'\downbow', r'\snappizzicato'),
        '32b': (),
        '33f': (r'\afterGrace', r'\trill'),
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
    """Two staves share a part. Only the upper staff changes key on beat two."""
    xml = """<score-partwise><part-list><score-part id="P1"><part-name>Music</part-name>
        </score-part></part-list><part id="P1"><measure number="1">
        <attributes><divisions>1</divisions><staves>2</staves>
        <transpose number="1"><chromatic>-2</chromatic></transpose>
        <transpose number="2"><chromatic>0</chromatic><octave-change>-1</octave-change></transpose></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><staff>1</staff></note>
        <attributes><transpose number="1"><chromatic>0</chromatic></transpose></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><staff>1</staff></note>
        <backup><duration>2</duration></backup>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><staff>2</staff></note>
        </measure></part></score-partwise>"""
    with TemporaryDirectory(prefix='ossia-transposition-') as temp:
        work = Path(temp)
        source = work / 'input.musicxml'
        source.write_text(xml, encoding='utf-8')
        output = work / 'staff.ly'
        subprocess.run([converter, source, output], cwd=work, check=True, capture_output=True)
        output.write_text(midi_check.midi_enabled(output.read_text(encoding='utf-8')), encoding='utf-8')
        subprocess.run([lilypond_root / 'bin/lilypond', '-dno-print-pages', output],
                       cwd=work, check=True, capture_output=True)
        events, tolerance = midi_check.from_midi(work / 'staff.midi', parser)
        difference = midi_check.first_difference([(48, 0, 2), (60, 0, 1), (62, 1, 1)], events, tolerance)
        if difference:
            raise AssertionError(f'staff transposition: {difference}')
    print('Staff transposition and mid-measure reset matched')
