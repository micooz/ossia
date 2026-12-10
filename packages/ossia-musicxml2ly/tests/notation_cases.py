#!/usr/bin/env python3
"""Check imported symbols and playback against selected MusicXML cases."""

from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

import midi_check
import run


def check(converter, lilypond_root, corpus):
    parser = midi_check.load_parser(lilypond_root / 'share/lilypond/2.26.0/python/midi.py')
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
