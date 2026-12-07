#!/usr/bin/env python3
"""Compare official PyTorch, the Ossia ONNX export, and a community export."""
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
import soxr
import torch
from beat_this.inference import load_model
from beat_this.preprocessing import LogMelSpect
from beat_this.model.postprocessor import Postprocessor
from export import BeatModel, LogMel, CHECKPOINT_SHA256


def error(a, b):
    diff = np.abs(np.asarray(a) - np.asarray(b))
    return {"max_abs": float(diff.max()), "mean_abs": float(diff.mean())}


def timed(fn, repetitions=3):
    fn()
    times = []
    for _ in range(repetitions):
        start = time.perf_counter()
        result = fn()
        times.append(time.perf_counter() - start)
    return result, {"median_s": statistics.median(times), "samples_s": times}


def session(path):
    opts = ort.SessionOptions()
    opts.intra_op_num_threads = 4
    opts.inter_op_num_threads = 1
    return ort.InferenceSession(str(path), sess_options=opts, providers=["CPUExecutionProvider"])


def main():
    p = argparse.ArgumentParser()
    p.add_argument("checkpoint", type=Path)
    p.add_argument("models", type=Path)
    p.add_argument("community", type=Path)
    p.add_argument("audio", nargs="+", type=Path)
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    assert hashlib.sha256(args.checkpoint.read_bytes()).hexdigest() == CHECKPOINT_SHA256
    torch.set_num_threads(4)
    official = LogMelSpect().eval()
    direct = LogMel(official).eval()
    model = BeatModel(load_model(str(args.checkpoint))).eval()
    our_mel, our_beat = session(args.models / "logmel.onnx"), session(args.models / "beat_this_final0.onnx")
    old_mel, old_beat = session(args.community / "logmel.onnx"), session(args.community / "final0.onnx")
    for f in args.models.glob("*.onnx"):
        onnx.checker.check_model(str(f), full_check=True)
    tests = []
    for name, audio in [("silence", np.zeros(22050, dtype=np.float32)),
                        ("tone", (0.2 * np.sin(2 * np.pi * 440 * np.arange(22050) / 22050)).astype(np.float32))]:
        tests.append((name, audio))
    for path in args.audio:
        data, rate = sf.read(path, dtype="float32", always_2d=True, frames=rate_limit(path))
        data = data.mean(axis=1)
        if rate != 22050:
            data = soxr.resample(data, rate, 22050).astype(np.float32)
        tests.append((f"{path.parent.name}/{path.name}", data[:22050 * 10]))
    postprocess = Postprocessor()
    report = {"system": platform.platform(), "processor": platform.processor(),
              "torch": torch.__version__, "onnx": onnx.__version__, "onnxruntime": ort.__version__,
              "threads": 4, "sample_rate": 22050, "cases": []}
    with torch.inference_mode():
        for name, audio in tests:
            x = torch.from_numpy(audio)
            original, t_orig = timed(lambda: official(x).numpy())
            dft = direct(x[None]).numpy()
            new, t_new = timed(lambda: our_mel.run(None, {"audio": audio[None]})[0])
            old, t_old = timed(lambda: old_mel.run(None, {"audio": audio[None]})[0])
            ref, b_orig = timed(lambda: [v.numpy() for v in model(torch.from_numpy(original[None]))])
            new_out, b_new = timed(lambda: our_beat.run(None, {"mel": new[None]}))
            same_new = our_beat.run(None, {"mel": original[None]})
            old_out, b_old = timed(lambda: old_beat.run(None, {"mel": old[None]}))
            same_old = old_beat.run(None, {"mel": original[None]})
            def peaks(values):
                return [v.tolist() for v in postprocess(*(torch.from_numpy(a[0]) for a in values))]
            ref_peaks, new_peaks, old_peaks = peaks(ref), peaks(new_out), peaks(old_out)
            report["cases"].append({"name": name, "samples": len(audio), "audio_sha256": hashlib.sha256(audio.tobytes()).hexdigest(),
                "frames": len(original), "peak_times": {"official": ref_peaks, "new": new_peaks, "community": old_peaks}, "mel": {"torch_dft": error(original, dft), "new": error(original, new), "community": error(original, old)},
                "beat_same_input": [error(a,b) for a,b in zip(ref,same_new)], "community_same_input": [error(a,b) for a,b in zip(ref,same_old)],
                "end_to_end": [error(a,b) for a,b in zip(ref,new_out)], "community_end_to_end": [error(a,b) for a,b in zip(ref,old_out)],
                "seconds": {"mel_torch":t_orig,"mel_new":t_new,"mel_community":t_old,"model_torch":b_orig,"model_new":b_new,"model_community":b_old}})
            print(name, len(original), report["cases"][-1]["end_to_end"], flush=True)
        lengths = []
        rng = np.random.default_rng(6)
        for length in [13, 51, 127, 512, 1500]:
            mel = rng.normal(size=(1, length, 128)).astype(np.float32)
            ref = [x.numpy() for x in model(torch.from_numpy(mel))]
            new = our_beat.run(None, {"mel": mel})
            old = old_beat.run(None, {"mel": mel})
            lengths.append({"frames": length, "new": [error(a,b) for a,b in zip(ref,new)], "community": [error(a,b) for a,b in zip(ref,old)]})
            print("length", length, lengths[-1]["new"], flush=True)
        report["dynamic_lengths"] = lengths
    failures = []
    for case in report["cases"]:
        if case["mel"]["new"]["max_abs"] > 0.001 or any(e["max_abs"] > 0.001 for e in case["end_to_end"]):
            failures.append(f"{case['name']}: numerical tolerance exceeded")
        if case["peak_times"]["official"] != case["peak_times"]["new"]:
            failures.append(f"{case['name']}: peak times differ")
    for entry in lengths:
        if any(e["max_abs"] > 0.001 for e in entry["new"]):
            failures.append(f"{entry['frames']} frames: numerical tolerance exceeded")
    report["failures"] = failures
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
    if failures:
        raise SystemExit("Validation failed: " + "; ".join(failures))


def rate_limit(path):
    return int(sf.info(path).samplerate * 10)


if __name__ == "__main__":
    main()
