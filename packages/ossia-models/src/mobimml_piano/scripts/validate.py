#!/usr/bin/env python3
"""Compare official PyTorch and ONNX output tensors on fixed audio windows."""
import argparse
import hashlib
import json
import platform
import statistics
import time
from pathlib import Path

import numpy as np
import onnx
import onnxruntime as ort
import soundfile as sf
import torch
from export import OUTPUTS, load_checkpoint


def session(path):
    options = ort.SessionOptions()
    options.intra_op_num_threads = 4
    options.inter_op_num_threads = 1
    return ort.InferenceSession(str(path), sess_options=options, providers=["CPUExecutionProvider"])


def run_timed(f):
    f()
    values, seconds = None, []
    for _ in range(3):
        start = time.perf_counter()
        values = f()
        seconds.append(time.perf_counter() - start)
    return values, {"median_s": statistics.median(seconds), "samples_s": seconds}


def compare(reference, actual):
    result = {}
    for name, a, b in zip(OUTPUTS, reference, actual):
        if a.shape != b.shape or not np.isfinite(a).all() or not np.isfinite(b).all():
            raise ValueError(f"invalid tensor {name}: {a.shape} {b.shape}")
        diff = np.abs(a.astype(np.float64) - b.astype(np.float64))
        result[name] = {"shape": list(a.shape), "max_abs": float(diff.max()), "mean_abs": float(diff.mean())}
    return result


def main():
    p = argparse.ArgumentParser()
    p.add_argument("checkpoint", type=Path)
    p.add_argument("model", type=Path)
    p.add_argument("community", type=Path)
    p.add_argument("audio", type=Path, help="16 kHz mono WAV, at least 20 seconds")
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    torch.set_num_threads(4)
    onnx.checker.check_model(str(args.model), full_check=True)
    model = load_checkpoint(args.checkpoint)
    new, old = session(args.model), session(args.community)
    assert [o.name for o in new.get_outputs()] == list(OUTPUTS)
    audio, rate = sf.read(args.audio, dtype="float32")
    if rate != 16000 or audio.ndim != 1 or len(audio) < 320000:
        raise ValueError("audio must be 16 kHz mono with at least 20 seconds")
    short = np.zeros(160000, dtype=np.float32)
    short[:16000] = audio[:16000]
    samples = [("silence", np.zeros(160000, dtype=np.float32)), ("short_padded", short),
               ("audio_start", audio[:160000]), ("audio_next", audio[160000:320000])]
    report = {"platform": platform.platform(), "torch": torch.__version__, "onnx": onnx.__version__,
              "onnxruntime": ort.__version__, "threads": 4, "cases": []}
    with torch.inference_mode():
        for name, waveform in samples:
            wave = waveform[None].copy()
            ref, rt = run_timed(lambda: [t.numpy() for t in model(torch.from_numpy(wave))])
            own, nt = run_timed(lambda: new.run(list(OUTPUTS), {"waveform": wave}))
            community, ct = run_timed(lambda: old.run(list(OUTPUTS), {"waveform": wave}))
            case = {"name": name, "sha256": hashlib.sha256(wave.tobytes()).hexdigest(),
                    "new": compare(ref, own), "community": compare(ref, community),
                    "seconds": {"torch": rt, "new": nt, "community": ct}}
            report["cases"].append(case)
            print(name, max(x["max_abs"] for x in case["new"].values()),
                  {k: round(v["median_s"], 3) for k, v in case["seconds"].items()}, flush=True)
    failures = [f"{case['name']}:{name}" for case in report["cases"] for name, entry in case["new"].items() if entry["max_abs"] > 0.001]
    report["failures"] = failures
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    if failures:
        raise SystemExit("Validation failed: " + ", ".join(failures))


if __name__ == "__main__":
    main()
