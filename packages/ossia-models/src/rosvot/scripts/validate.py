"""Validate exported ROSVOT ONNX graphs against the unmodified official PyTorch models."""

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


def check_array(name: str, actual: np.ndarray, expected: np.ndarray, rel_tol: float, corr_min: float = 0.9995) -> dict:
    if actual.shape != expected.shape or not np.all(np.isfinite(actual)):
        raise ValueError(f"{name}: shape mismatch or non-finite values")
    max_abs = float(np.max(np.abs(actual - expected)))
    peak = float(np.max(np.abs(expected)))
    rel = max_abs / max(peak, 1e-12)
    corr = float(np.corrcoef(actual.ravel(), expected.ravel())[0, 1])
    print(f"  [{name}] shape={list(actual.shape)} max_abs={max_abs:.3e} rel={rel:.3e} corr={corr:.6f}")
    if rel > rel_tol or corr < corr_min:
        raise ValueError(f"{name} parity failed: rel={rel:.3e} (tol={rel_tol}), corr={corr:.6f}")
    return {"shape": list(actual.shape), "maxAbsErr": max_abs, "relErr": rel, "corr": corr}


def validate(source_dir: Path, weights_dir: Path, output_dir: Path, report_path: Path | None) -> dict:
    torch.manual_seed(0)
    np.random.seed(0)

    rmvpe, rwbd, rosvot, _, _ = export.load_upstream_models(source_dir, weights_dir)
    rwbd_ref = export.RwbdWrapper(rwbd).eval()
    enc_ref = export.RosvotEncoderWrapper(rosvot).eval()
    pitch_ref = export.RosvotPitchWrapper(rosvot).eval()

    rmvpe_sess = make_session(output_dir / "rmvpe.onnx")
    rwbd_sess = make_session(output_dir / "rwbd.onnx")
    enc_sess = make_session(output_dir / "rosvot-encoder.onnx")
    pitch_sess = make_session(output_dir / "rosvot-pitch.onnx")

    file_names = (
        "rmvpe-mel.f32",
        "rmvpe.onnx",
        "rosvot-encoder.onnx",
        "rosvot-mel.f32",
        "rosvot-pitch.onnx",
        "rwbd.onnx",
    )
    results = {
        "files": {
            name: {
                "sizeBytes": (output_dir / name).stat().st_size,
                "sha256": export.sha256_file(output_dir / name),
            }
            for name in file_names
        },
        "rmvpeChecks": {},
        "rwbdChecks": {},
        "encoderChecks": {},
        "pitchChecks": {},
    }

    with torch.no_grad():
        for frames in (64, 256):
            mel = torch.randn(1, 128, frames)
            ref = rmvpe(mel).numpy()
            t0 = time.perf_counter()
            got = rmvpe_sess.run(None, {"mel": mel.numpy()})[0]
            dt = time.perf_counter() - t0
            print(f"RMVPE T={frames} ({dt:.2f}s CPU):")
            results["rmvpeChecks"][f"T={frames}"] = {
                "cpuSeconds": round(dt, 3),
                **check_array(f"hidden(T={frames})", got, ref, rel_tol=2e-3, corr_min=0.9998),
            }

        for frames in (96, 320):
            mel = torch.randn(1, frames, 40)
            pitch = torch.randint(1, 200, (1, frames), dtype=torch.long)
            uv = torch.randint(0, 2, (1, frames), dtype=torch.long)
            wbd = torch.zeros((1, frames), dtype=torch.long)
            wbd[0, frames // 3] = 1
            wbd[0, (2 * frames) // 3] = 1

            ref_wbd = rwbd_ref(mel, pitch, uv).numpy()
            t0 = time.perf_counter()
            got_wbd = rwbd_sess.run(None, {"mel": mel.numpy(), "pitch": pitch.numpy(), "uv": uv.numpy()})[0]
            dt_wbd = time.perf_counter() - t0
            print(f"RWBD T={frames} ({dt_wbd:.2f}s CPU):")
            results["rwbdChecks"][f"T={frames}"] = {
                "cpuSeconds": round(dt_wbd, 3),
                **check_array(f"word_bd_logits(T={frames})", got_wbd, ref_wbd, rel_tol=2e-4),
            }

            ref_feat, ref_bd, ref_attn = enc_ref(mel, wbd, pitch, uv)
            t0 = time.perf_counter()
            got_feat, got_bd, got_attn = enc_sess.run(
                None,
                {"mel": mel.numpy(), "word_bd": wbd.numpy(), "pitch": pitch.numpy(), "uv": uv.numpy()},
            )
            dt_enc = time.perf_counter() - t0
            print(f"ROSVOT Encoder T={frames} ({dt_enc:.2f}s CPU):")
            results["encoderChecks"][f"T={frames}"] = {
                "cpuSeconds": round(dt_enc, 3),
                "feat": check_array(f"feat(T={frames})", got_feat, ref_feat.numpy(), rel_tol=2e-4),
                "note_bd_logits": check_array(f"note_bd_logits(T={frames})", got_bd, ref_bd.numpy(), rel_tol=2e-4),
                "attn": check_array(f"attn(T={frames})", got_attn, ref_attn.numpy(), rel_tol=2e-4),
            }

        for n_notes in (1, 12, 64):
            agg = torch.randn(1, n_notes, 256)
            ref_logits = pitch_ref(agg).numpy()
            got_logits = pitch_sess.run(None, {"note_aggregate": agg.numpy()})[0]
            argmax_agree = float(np.mean(got_logits.argmax(-1) == ref_logits.argmax(-1)))
            if argmax_agree < 1.0:
                raise ValueError(f"ROSVOT pitch argmax disagreement at N={n_notes}: {argmax_agree}")
            print(f"ROSVOT Pitch N={n_notes} (argmax={argmax_agree*100:.0f}%):")
            results["pitchChecks"][f"N={n_notes}"] = {
                "argmaxAgreement": argmax_agree,
                **check_array(f"note_logits(N={n_notes})", got_logits, ref_logits, rel_tol=2e-4),
            }

    if report_path is not None:
        report_path.write_text(json.dumps(results, indent=2) + "\n")
    return results


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--weights", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--report", type=Path, default=None)
    args = parser.parse_args()
    validate(args.source, args.weights, args.output, args.report)


if __name__ == "__main__":
    main()
