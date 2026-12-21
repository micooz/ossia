"""Validate exported Transkun v2 ONNX graphs against the unmodified official PyTorch model."""

import argparse
import json
from pathlib import Path
import time
import numpy as np
import onnx
import onnxruntime as ort
import torch
import export


def make_session(path: Path) -> ort.InferenceSession:
    onnx.checker.check_model(str(path))
    opts = ort.SessionOptions()
    opts.intra_op_num_threads = 4
    opts.enable_mem_pattern = False
    return ort.InferenceSession(str(path), opts, providers=["CPUExecutionProvider"])


def check_array(name: str, actual: np.ndarray, expected: np.ndarray, tol: float) -> dict:
    if actual.shape != expected.shape or not np.all(np.isfinite(actual)):
        raise ValueError(f"{name}: shape mismatch or non-finite output")
    max_abs = float(np.max(np.abs(actual - expected)))
    peak = float(np.max(np.abs(expected)))
    rel = max_abs / max(peak, 1e-12)
    corr = float(np.corrcoef(actual.ravel(), expected.ravel())[0, 1])
    print(f"  [{name}] shape={list(actual.shape)} max_abs={max_abs:.3e} rel={rel:.3e} corr={corr:.6f}")
    if rel > tol or corr < 0.9999:
        raise ValueError(f"{name} parity check failed: rel={rel:.3e}, corr={corr:.6f}")
    return {"shape": list(actual.shape), "maxAbsErr": max_abs, "relErr": rel, "corr": corr}


def validate(output_dir: Path, report_path: Path | None) -> dict:
    torch.manual_seed(0)
    np.random.seed(0)
    model, _, _ = export.load_upstream_model()
    main_ref = export.MainWrapper(model).eval()
    heads_ref = export.HeadWrapper(model).eval()

    main_sess = make_session(output_dir / "transkun.onnx")
    heads_sess = make_session(output_dir / "transkun-heads.onnx")

    # Verify extracted front-end buffers against the model byte-for-byte.
    fe = model.framewiseFeatureExtractor
    want_mels = fe.freq2mels.detach().cpu().numpy().astype("<f4")
    got_mels = np.frombuffer((output_dir / "freq2mels.f32").read_bytes(), dtype="<f4").reshape(2049, 229)
    assert np.array_equal(got_mels, want_mels), "freq2mels.f32 mismatch"

    spec = fe.spectrogramExtractor
    want_wins = torch.cat([spec.win.unsqueeze(0), spec.winGen.get().t()], dim=0).detach().cpu().numpy().astype("<f4")
    got_wins = np.frombuffer((output_dir / "windows.f32").read_bytes(), dtype="<f4").reshape(6, 4096)
    assert np.array_equal(got_wins, want_wins), "windows.f32 mismatch"

    want_syms = np.array(model.targetMIDIPitch, dtype="<i4")
    got_syms = np.frombuffer((output_dir / "symbols.i32").read_bytes(), dtype="<i4")
    assert np.array_equal(got_syms, want_syms), "symbols.i32 mismatch"

    results = {
        "files": {
            name: {
                "sizeBytes": (output_dir / name).stat().st_size,
                "sha256": export.sha256_file(output_dir / name),
            }
            for name in ("freq2mels.f32", "symbols.i32", "transkun-heads.onnx", "transkun.onnx", "windows.f32")
        },
        "mainChecks": {},
        "headChecks": {},
    }

    with torch.no_grad():
        for frames in (64, 200, 691):
            feat = torch.randn(1, frames, 229, 6)
            s_ref, ctx_ref = main_ref(feat)
            t0 = time.perf_counter()
            s_got, ctx_got = main_sess.run(None, {"featuresBatch": feat.numpy()})
            elapsed = time.perf_counter() - t0
            print(f"Main graph T={frames} ({elapsed:.2f}s CPU):")
            results["mainChecks"][f"T={frames}"] = {
                "cpuSeconds": round(elapsed, 3),
                "S": check_array(f"S(T={frames})", s_got, s_ref.numpy(), 1e-4),
                "ctx": check_array(f"ctx(T={frames})", ctx_got, ctx_ref.numpy(), 1e-4),
            }

        for count in (1, 16, 128):
            attr = torch.randn(count, 768)
            v_ref, of_ref = heads_ref(attr)
            v_got, of_got = heads_sess.run(None, {"attr": attr.numpy()})
            print(f"Heads graph N={count}:")
            vel_match = float(np.mean(v_got.argmax(-1) == v_ref.numpy().argmax(-1)))
            if vel_match < 1.0:
                raise ValueError(f"Velocity argmax disagreement at N={count}: {vel_match}")
            results["headChecks"][f"N={count}"] = {
                "velocityArgmaxAgreement": vel_match,
                "velLogits": check_array(f"velLogits(N={count})", v_got, v_ref.numpy(), 1e-4),
                "ofRaw": check_array(f"ofRaw(N={count})", of_got, of_ref.numpy(), 1e-4),
            }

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
