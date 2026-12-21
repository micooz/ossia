"""Validate official Spotify Basic Pitch ONNX model (`nmp.onnx`) on CPU."""

import argparse
import json
import math
from pathlib import Path
import time
import numpy as np
import onnx
import onnxruntime as ort
import fetch

SAMPLE_RATE = 22_050
AUDIO_N_SAMPLES = 43_844
MIDI_OFFSET = 21


def make_harmonic_tone(freqs: list[float], duration_samples: int = AUDIO_N_SAMPLES) -> np.ndarray:
    t = np.arange(duration_samples, dtype=np.float32) / SAMPLE_RATE
    y = np.zeros(duration_samples, dtype=np.float32)
    env = np.minimum(1.0, t / 0.02) * np.exp(-0.5 * t)
    for f0 in freqs:
        for h in range(1, 5):
            if f0 * h < SAMPLE_RATE / 2:
                y += (0.25 / h) * np.sin(2.0 * math.pi * f0 * h * t) * env
    return np.clip(y, -1.0, 1.0)[None, :, None]


def validate(output_dir: Path, report_path: Path | None = None) -> dict:
    onnx_path = output_dir / "nmp.onnx"
    onnx.checker.check_model(str(onnx_path))

    opts = ort.SessionOptions()
    opts.intra_op_num_threads = 4
    opts.enable_mem_pattern = False
    session = ort.InferenceSession(str(onnx_path), opts, providers=["CPUExecutionProvider"])

    cases = [
        ("silence", np.zeros((1, AUDIO_N_SAMPLES, 1), dtype=np.float32), []),
        ("a4_440hz", make_harmonic_tone([440.0]), [69]),
        ("c_major_triad", make_harmonic_tone([261.63, 329.63, 392.00]), [60, 64, 67]),
    ]

    results = {
        "file": onnx_path.name,
        "sizeBytes": onnx_path.stat().st_size,
        "sha256": fetch.sha256_file(onnx_path),
        "cases": {},
    }

    for name, wav, expected_pitches in cases:
        t0 = time.perf_counter()
        note, onset, contour = session.run(
            ["StatefulPartitionedCall:1", "StatefulPartitionedCall:2", "StatefulPartitionedCall:0"],
            {"serving_default_input_2:0": wav},
        )
        elapsed = time.perf_counter() - t0
        for label, arr, want in (("note", note, (1, 172, 88)), ("onset", onset, (1, 172, 88)), ("contour", contour, (1, 172, 264))):
            if arr.shape != want or not np.all(np.isfinite(arr)):
                raise ValueError(f"{name}/{label}: invalid shape {arr.shape} or non-finite values")
            if float(arr.min()) < -1e-5 or float(arr.max()) > 1.0 + 1e-5:
                raise ValueError(f"{name}/{label}: probability out of [0, 1]")

        max_note = float(note.max())
        active_pitches = [
            int(idx + MIDI_OFFSET)
            for idx in np.where(note[0].max(axis=0) > 0.5)[0]
        ]
        for pitch in expected_pitches:
            if pitch not in active_pitches:
                raise ValueError(f"{name}: expected active MIDI pitch {pitch}, got {active_pitches}")
        if not expected_pitches and max_note > 0.3:
            raise ValueError(f"silence produced unexpectedly high note activation: {max_note}")

        rtf = elapsed / (AUDIO_N_SAMPLES / SAMPLE_RATE)
        results["cases"][name] = {
            "cpuMs": round(elapsed * 1000.0, 2),
            "cpuRtf": round(rtf, 4),
            "maxNoteProb": round(max_note, 4),
            "activePitches": active_pitches,
        }
        print(f"[{name}] cpu={elapsed*1000:.1f}ms (RTF {rtf:.4f}) max_note={max_note:.4f} active={active_pitches}")

    if report_path is not None:
        report_path.write_text(json.dumps(results, indent=2) + "\n")
    return results


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--report", type=Path, default=None)
    args = parser.parse_args()
    validate(args.output, args.report)


if __name__ == "__main__":
    main()
