"""Media derived for display only. The evaluator never reads these events."""

import re
import subprocess
import sys
import tempfile
import wave
from collections import defaultdict, deque
from io import BytesIO
from pathlib import Path


def performance(path):
    """Return seconds, sounding duration, pitch, velocity and percussion flag per note."""
    import mido

    try:
        midi = mido.MidiFile(path)
    except mido.midifiles.meta.KeySignatureError as error:
        raise ValueError("MIDI 调号超出范围") from error
    if midi.type == 2 or midi.ticks_per_beat <= 0:
        raise ValueError("需要带节拍的 MIDI 0 或 1")
    notes = []
    down = defaultdict(deque)
    pedal = set()
    held = defaultdict(dict)
    now = 0

    def release(note):
        note[1] = round(max(0, now - note[0]), 6)

    for msg in midi:  # mido applies the tempo map before yielding deltas
        now += msg.time
        ch = getattr(msg, "channel", None)
        if msg.type == "control_change" and msg.control == 64:
            if msg.value >= 64:
                pedal.add(ch)
            else:
                pedal.discard(ch)
                for note in held.pop(ch, {}).values():
                    release(note)
        if msg.type not in ("note_on", "note_off"):
            continue
        key = ch, msg.note
        if msg.type == "note_on" and msg.velocity:
            if msg.note in held[ch]:
                release(held[ch].pop(msg.note))
            note = [round(now, 6), 0, msg.note, msg.velocity, ch == 9]
            notes.append(note)
            if ch == 9:
                note[1] = 0.42
            else:
                down[key].append(note)
        elif ch != 9 and down[key]:
            note = down[key].popleft()
            if ch in pedal and not down[key]:
                held[ch][msg.note] = note
            else:
                release(note)
    for group in held.values():
        for note in group.values():
            release(note)
    if any(down.values()):
        raise ValueError("MIDI 存在未结束的音符")
    if not notes:
        raise ValueError("没有可试听的音符")
    return notes, max(now, max(n[0] + n[1] for n in notes))


def waveform(path):
    """Peak envelope from the most significant byte of each PCM sample."""
    peaks = []
    with wave.open(str(path)) as wav:
        frames = wav.getnframes()
        if not frames:
            raise ValueError("空音频")
        width = wav.getsampwidth()
        block = (frames + 1599) // 1600
        for _ in range(0, frames, block):
            samples = wav.readframes(block)[width - 1 :: width]
            if width == 1:
                peaks.append(max(max(samples) - 128, 128 - min(samples)))
            else:
                signed = memoryview(samples).cast("b")
                peaks.append(max(max(signed), -min(signed)))
        return peaks, frames / wav.getframerate()


def pdf_pages(path):
    import pypdfium2 as pdfium

    with pdfium.PdfDocument(path) as doc:
        for page in doc:
            try:
                bitmap = page.render(scale=min(2.5, 3200 / max(page.get_size())))
                try:
                    data = BytesIO()
                    bitmap.to_pil().save(data, format="PNG")
                    yield data.getvalue()
                finally:
                    bitmap.close()
            finally:
                page.close()


def xml_pages(path):
    # Isolate native import errors in malformed model output from report publication.
    with tempfile.TemporaryDirectory() as temp:
        result = subprocess.run(
            [sys.executable, __file__, path, temp], capture_output=True, timeout=60, check=False
        )
        if result.returncode:
            raise ValueError("Verovio 无法排版此 MusicXML")
        for page in sorted(Path(temp).glob("*.svg")):
            yield page.read_bytes()


def engrave(source, engine, directory):
    """Add playback to a rendering copy of a single converter-produced score."""
    text = source.read_text()
    # musicxml2ly places an explicit layout in the score. Ossia emits a
    # global layout after it, so adding MIDI also requires an explicit layout.
    if text.count(r"\score") != 1:
        raise ValueError("需要单个乐谱块")
    head, score = text.split(r"\score")
    end = re.search(r"(?m)^\s*\}\s*(?=\\paper\b|\Z)", score)
    if not end:
        raise ValueError("无法确定乐谱结尾")
    body = score[: end.start()]
    if not re.search(r"(?m)^[ \t]*\\layout\s*\{", body):
        body += "\n\\layout {}"
    if not re.search(r"(?m)^[ \t]*\\midi\s*\{", body):
        body += "\n\\midi {}"
    text = head + r"\score" + body + "\n" + score[end.start() :]
    (directory / "score.ly").write_text(text)
    subprocess.run(
        [engine / "bin/lilypond", "-dno-point-and-click", "score.ly"],
        cwd=directory,
        timeout=90,
        capture_output=True,
        check=True,
    )


if __name__ == "__main__":
    import verovio

    toolkit = verovio.toolkit()
    toolkit.setOptions({"svgViewBox": True, "xmlIdSeed": 1})
    if not toolkit.loadFile(sys.argv[1]) or not toolkit.getPageCount():
        sys.exit(1)
    for number in range(1, toolkit.getPageCount() + 1):
        (Path(sys.argv[2]) / f"{number:06}.svg").write_text(toolkit.renderToSVG(number))
