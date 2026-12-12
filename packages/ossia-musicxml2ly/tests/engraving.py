"""Render a short MusicXML example with tagged grobs and MIDI in one pass."""

import re
import subprocess
import xml.etree.ElementTree as ET

import midi_check


def source_position(node):
    link = node.find('.//{*}a').get('{http://www.w3.org/1999/xlink}href')
    return tuple(map(int, link.rsplit(':', 3)[1:]))


def positions(node):
    for group in node.iter():
        match = re.fullmatch(r'translate\(([^,]+),\s*([^)]+)\)', group.get('transform', ''))
        if match:
            yield tuple(map(float, match.groups()))


def position(node):
    return next(positions(node))


def render(converter, lilypond_root, work, label, xml, layout):
    source = work / f'{label}.musicxml'
    source.write_text(xml, encoding='utf-8')
    output = work / f'{label}.ly'
    conversion = subprocess.run([converter, source, output], cwd=work, check=True,
                                capture_output=True, timeout=60)
    text = midi_check.midi_enabled(output.read_text(encoding='utf-8'))
    output.write_text(text.replace(r'\midi {}', layout + r'\midi {}'), encoding='utf-8')
    engraving = subprocess.run([lilypond_root / 'bin/lilypond', '--svg', output],
                               cwd=work, check=True, capture_output=True, timeout=60)
    return ET.parse(output.with_suffix('.svg')), conversion.stderr, engraving.stderr
