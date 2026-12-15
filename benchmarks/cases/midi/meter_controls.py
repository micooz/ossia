"""Deterministic metrical contrasts with score-free performance MIDI inputs."""

from io import BytesIO

import mido

from performance_meter import pulses


def controls():
    """Generate paired performances with and without pickup and tempo drift."""
    for meter in [(2, 2), (2, 4), (3, 2), (3, 4), (3, 8), (4, 4), (6, 8), (9, 8),
                  (12, 8), (12, 16), (5, 4), (7, 8), (6, 4), (6, 16)]:
        yield [meter], 0, "chords"
        yield [meter], 1, "arpeggio"
    for meters in [[(3, 4), (4, 4)], [(2, 4), (6, 8)], [(4, 4), (3, 4), (4, 4)]]:
        yield meters, 0, "syncopation"
        yield meters, 2, "sparse"


def performance(meters, pickup_halves, texture):
    """Render seconds as fixed-tempo MIDI ticks. Keep all reference labels external."""
    changes = []
    events = []
    micros = 500_000
    # At this resolution and tempo each tick is one millisecond.
    midi = mido.MidiFile(type=0, ticks_per_beat=500)
    track = midi.add_track()
    track.append(mido.MetaMessage("set_tempo", tempo=micros))
    now = 880 if pickup_halves else 120
    n, d = meters[0]
    pickup = n * 1920 // d // pulses(n, d) * pickup_halves // 2

    def note(at, length, pitch, velocity):
        events.extend([(at, pitch, velocity), (at + length, pitch, 0)])

    if pickup:
        note(now, 170, 67, 66)
        if pickup_halves == 2:
            changes.append((now, "b"))
        now += 290 * pickup_halves
    for n, d in meters:
        count = pulses(n, d)
        division = 3 if count != n else 2
        for bar in range(12):
            for beat in range(count):
                # Vary the performed pulse without embedding a time signature.
                # Otherwise 2/2 and 2/4 can generate byte-identical input.
                step = {2: 640, 4: 500, 8: 360, 16: 280}[d]
                if division == 3:
                    step += 90
                if pickup:
                    step += 20 * (abs(bar - 6) - 4)
                label = "b" if beat else "db"
                if not bar and not beat:
                    label += f",{n}/{d}"
                changes.append((now, label))
                bass = [36, 41, 43, 36][bar % 4]
                if not beat and texture != "syncopation":
                    note(now, step - 40, bass, 100)
                if texture == "chords":
                    for pitch in (bass + 24, bass + 28, bass + 31):
                        note(now, step // 2, pitch, 82 if not beat else 63)
                elif texture == "arpeggio":
                    for i in range(division):
                        note(now + i * step // division, step // division - 30,
                             bass + (24, 28, 31)[i], 76 if not i else 48)
                elif texture == "syncopation":
                    note(now + step // 2, step - 30, bass + 24, 80)
                elif texture == "sparse" and beat == count - 1:
                    note(now, step - 40, 72, 64)
                now += step
    previous = 0
    for time, pitch, velocity in sorted(events):
        track.append(mido.Message("note_on" if velocity else "note_off", note=pitch,
                                  velocity=velocity, time=time - previous))
        previous = time
    output = BytesIO()
    midi.save(file=output)
    labels = "".join(f"{t/1000} {t/1000} {label}\n" for t, label in changes)
    return output.getvalue(), labels.encode(), pickup
