"""Generate small original MIDI fixtures with known written timing."""

import mido


def create(directory):
    directory.mkdir(parents=True, exist_ok=True)
    cases = {
        "piano-grid": [(0, 60, 0, 480), (0, 64, 480, 480), (0, 67, 960, 960), (0, 48, 0, 1920)],
        "piano-pedal": [(0, 60, 0, 480), (0, 64, 480, 480), (0, 67, 960, 480)],
        "piano-two-staff-pedal": [(0, 60, 0, 480), (0, 48, 0, 480)],
        "piano-bass-pedal": [(0, 48, 0, 480), (0, 50, 480, 480)],
        "flute-grid": [(0, 72, 0, 480), (0, 74, 480, 480), (0, 76, 960, 960)],
        "cello-grid": [(0, 48, 0, 480), (0, 50, 480, 480), (0, 52, 960, 960)],
        "guitar-grid": [(0, 60, 0, 480), (0, 64, 480, 480), (0, 67, 960, 960)],
        "two-instruments": [(0, 60, 0, 960), (1, 60, 0, 480), (1, 62, 480, 480)],
        "two-instruments-pedal": [(0, 60, 0, 480), (1, 60, 0, 960)],
        "two-channel-pedal": [(0, 60, 0, 480), (1, 60, 0, 960)],
        "half-pedal": [(0, 60, 0, 480), (0, 64, 480, 480)],
        "triplets": [(0, 60, 0, 160), (0, 62, 160, 160), (0, 64, 320, 160), (0, 65, 480, 480)],
        "meter-change": [(0, 60, 0, 480), (0, 62, 480, 480), (0, 64, 960, 480), (0, 65, 1440, 480)],
    }
    programs = {"flute-grid": 73, "cello-grid": 42, "guitar-grid": 24}
    for name, notes in cases.items():
        midi = mido.MidiFile(type=1, ticks_per_beat=480)
        conductor = mido.MidiTrack()
        conductor.append(mido.MetaMessage("set_tempo", tempo=500000))
        conductor.append(mido.MetaMessage("time_signature", numerator=3 if name == "meter-change" else 4, denominator=4))
        if name == "meter-change":
            conductor.append(mido.MetaMessage("time_signature", numerator=4, denominator=4, time=1440))
        midi.tracks.append(conductor)
        for channel in sorted({note[0] for note in notes}):
            track = mido.MidiTrack()
            track.append(mido.Message("program_change", channel=channel, program=73 if channel == 1 else programs.get(name, 0)))
            events = []
            for ch, pitch, start, duration in notes:
                if ch == channel:
                    events.extend([(start, 1, mido.Message("note_on", channel=ch, note=pitch, velocity=90)),
                                   (start + duration, 0, mido.Message("note_off", channel=ch, note=pitch, velocity=0))])
            if (name in ("piano-pedal", "piano-two-staff-pedal", "piano-bass-pedal", "two-instruments-pedal", "half-pedal") and channel == 0) or name == "two-channel-pedal":
                events.extend([(240, 0, mido.Message("control_change", channel=channel, control=64, value=80 if name == "half-pedal" else 127)),
                               (1200, 0, mido.Message("control_change", channel=channel, control=64, value=0))])
            previous = 0
            for tick, _, message in sorted(events, key=lambda event: (event[0], event[1])):
                track.append(message.copy(time=tick - previous))
                previous = tick
            midi.tracks.append(track)
        midi.save(directory / f"{name}.mid")
    return [(name, directory / f"{name}.mid", directory / f"{name}.mid") for name in cases]
