#!/usr/bin/env python3
"""Check playback order of repeat endings with independently chosen pitches."""

import argparse
from fractions import Fraction
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET

import midi_check
import run


def check(converter, root, corpus):
    root = root.resolve(strict=True)
    converter = converter.resolve(strict=True)
    run.check_corpus(corpus)
    source = corpus / 'xmlFiles' / run.ENDING_CASE
    midi_parser = midi_check.load_parser(root / f'share/lilypond/{run.LILYPOND_VERSION}/python/midi.py')
    with TemporaryDirectory(prefix='ossia-ending-order-') as temp:
        work = Path(temp)
        score = ET.parse(source)
        for measure, step in zip(score.findall('./part/measure'), 'CDEF', strict=True):
            measure.find('./note/pitch/step').text = step
        xml = work / 'input.musicxml'
        lily = work / 'score.ly'
        score.write(xml, encoding='utf-8', xml_declaration=True)
        subprocess.run([converter, xml, lily], check=True, capture_output=True)
        text = midi_check.midi_enabled(lily.read_text(encoding='utf-8'))
        text, count = re.subn(r'(\\score\s*\{)', r'\1 \\unfoldRepeats', text, count=1)
        if count != 1:
            raise ValueError('cannot find score to unfold')
        lily.write_text(text, encoding='utf-8')
        subprocess.run([root / 'bin/lilypond', '-dno-print-pages', '-o', work / 'result', lily],
                       cwd=work, check=True, capture_output=True)
        actual, tolerance = midi_check.from_midi(work / 'result.midi', midi_parser)
        expected = [(pitch, Fraction(4 * index), Fraction(4))
                    for index, pitch in enumerate((72, 74, 72, 76, 77))]
        difference = midi_check.first_difference(sorted(expected), actual, tolerance)
        if difference:
            raise AssertionError(difference)
        print('Repeat ending pitch order matched: C D C E F')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--converter', type=Path, required=True)
    parser.add_argument('--lilypond-root', type=Path, required=True)
    parser.add_argument('--corpus', type=Path, default=Path(__file__).resolve().parent / 'corpus')
    args = parser.parse_args()
    check(args.converter, args.lilypond_root, args.corpus)


if __name__ == '__main__':
    main()
