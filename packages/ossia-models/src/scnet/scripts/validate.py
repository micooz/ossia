"""Validate exported SCNet FP32 ONNX against the unmodified official PyTorch model."""

import argparse
import json
import math
from pathlib import Path
import time
import numpy as np
import onnx
import onnxruntime as ort
import torch
import export


def snr_db(actual: np.ndarray, expected: np.ndarray) -> float:
    signal = float(np.sum(expected.astype(np.float64) ** 2))
    noise = float(np.sum((actual.astype(np.float64) - expected.astype(np.float64)) ** 2))
    if noise == 0.0:
        return float("inf")
    if signal == 0.0:
        return 0.0
    return 10.0 * math.log10(signal / noise)


def validate(weights_dir: Path, output_dir: Path, report_path: Path | None) -> dict:
    onnx_path = output_dir / "scnet.onnx"
    onnx.checker.check_model(str(onnx_path))

    # Load a fresh, unmodified upstream PyTorch model (without Core patches) as oracle.
    torch.manual_seed(0)
    model = export.load_upstream_model(weights_dir)

    opts = ort.SessionOptions()
    opts.intra_op_num_threads = 4
    opts.enable_mem_pattern = False
    session = ort.InferenceSession(
        str(onnx_path), opts, providers=["CPUExecutionProvider"]
    )

    t = torch.arange(export.SEGMENT, dtype=torch.float32) / 44_100.0
    tone_l = sum(
        torch.sin(2.0 * math.pi * f * t) / k
        for k, f in enumerate((110.0, 220.0, 440.0, 880.0, 1760.0), 1)
    )
    tone_r = sum(
        torch.cos(2.0 * math.pi * f * t) / k
        for k, f in enumerate((130.81, 261.63, 523.25, 1046.5, 2093.0), 1)
    )
    cases = [
        ("silence", torch.zeros(1, 2, export.SEGMENT)),
        ("noise", 0.1 * torch.randn(1, 2, export.SEGMENT)),
        ("stereo_tones", 0.2 * torch.stack([tone_l, tone_r])[None]),
    ]

    results = {
        "file": onnx_path.name,
        "sizeBytes": onnx_path.stat().st_size,
        "sha256": export.sha256_file(onnx_path),
        "cases": {},
    }

    with torch.no_grad():
        for name, mix in cases:
            expected = model(mix).numpy()
            spec, pad = export.stft_mix(model, mix)
            t0 = time.perf_counter()
            out_spec = session.run(None, {"mix_spec": spec.numpy()})[0]
            elapsed = time.perf_counter() - t0
            actual = export.istft_stems(model, torch.from_numpy(out_spec), pad).numpy()

            if actual.shape != expected.shape or not np.all(np.isfinite(actual)):
                raise ValueError(f"{name}: invalid output shape or non-finite values")

            max_abs = float(np.max(np.abs(actual - expected)))
            peak = float(np.max(np.abs(expected)))
            rel = max_abs / max(peak, 1e-12)
            total_snr = round(snr_db(actual, expected), 2)
            stem_snr = {
                stem: round(snr_db(actual[0, i], expected[0, i]), 2)
                for i, stem in enumerate(model.sources)
            }
            rtf = elapsed / (export.SEGMENT / 44_100.0)
            results["cases"][name] = {
                "maxAbsErr": max_abs,
                "relErr": rel,
                "totalSnrDb": total_snr,
                "stemSnrDb": stem_snr,
                "cpuSeconds": round(elapsed, 3),
                "cpuRtf": round(rtf, 3),
            }
            print(
                f"[{name}] max_abs={max_abs:.3e} rel={rel:.3e} total_snr={total_snr:.2f} dB stems={stem_snr} time={elapsed:.2f}s (RTF {rtf:.2f})"
            )
            if name == "silence":
                if max_abs > 1e-5:
                    raise ValueError(f"silence max_abs too large: {max_abs}")
            else:
                if rel > 1e-4:
                    raise ValueError(f"{name} relative error {rel:.3e} exceeds 1e-4")
                if total_snr < 95.0:
                    raise ValueError(f"{name} total SNR {total_snr:.2f} dB below 95 dB")

    if report_path is not None:
        report_path.write_text(json.dumps(results, indent=2) + "\n")
    return results


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--weights", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--report", type=Path, default=None)
    args = parser.parse_args()
    validate(args.weights, args.output, args.report)


if __name__ == "__main__":
    main()
