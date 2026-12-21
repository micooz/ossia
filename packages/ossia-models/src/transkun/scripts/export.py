"""Export official Transkun v2.0.1 PyTorch checkpoint to self-contained ONNX (opset 18)."""

import argparse
import hashlib
import json
from pathlib import Path
import moduleconf
import numpy as np
import onnx
import torch
import torch.nn.functional as F
import transkun

# PyTorch >= 2.16 removed torch.jit.script; Transkun's CRF module decorates eager helpers with it.
if not hasattr(torch.jit, "script"):
    torch.jit.script = lambda fn, *args, **kwargs: fn

SCRIPTS_DIR = Path(__file__).resolve().parent
PINS = json.loads((SCRIPTS_DIR / "checkpoints.json").read_text())


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def load_upstream_model():
    """Verify official transkun 2.0.1 pretrained config & checkpoint hashes and load model."""
    pkg_dir = Path(transkun.__file__).resolve().parent
    conf_path = pkg_dir / "pretrained" / "2.0.conf"
    ckpt_path = pkg_dir / "pretrained" / "2.0.pt"

    for key, path in (("conf_sha256", conf_path), ("checkpoint_sha256", ckpt_path)):
        expected = PINS.get(key)
        actual = sha256_file(path)
        if expected is not None and actual != expected:
            raise ValueError(f"SHA-256 mismatch for {path.name}: expected {expected}, got {actual}")

    cm = moduleconf.parseFromFile(str(conf_path))
    model = cm["Model"].module.TransKun(conf=cm["Model"].config)
    ckpt = torch.load(str(ckpt_path), map_location="cpu", weights_only=False)
    state = ckpt["best_state_dict"] if "best_state_dict" in ckpt else ckpt["state_dict"]
    model.load_state_dict(state, strict=False)
    return model.eval(), conf_path, ckpt_path


def consolidate_onnx(raw_path: Path, final_path: Path) -> None:
    graph = onnx.load(str(raw_path))
    onnx.save(graph, str(final_path), save_as_external_data=False)
    raw_path.unlink(missing_ok=True)
    Path(str(raw_path) + ".data").unlink(missing_ok=True)
    onnx.checker.check_model(str(final_path))


class MainWrapper(torch.nn.Module):
    def __init__(self, model):
        super().__init__()
        self.backbone = model.backbone
        self.scorer = model.scorer
        self.register_buffer("outputIndices", torch.tensor(model.targetMIDIPitch))

    def forward(self, features_batch: torch.Tensor):
        ctx = self.backbone(features_batch, outputIndices=self.outputIndices)
        s_batch, _ = self.scorer(ctx)
        s = s_batch.flatten(-2, -1)
        return s, ctx.squeeze(0)


class HeadWrapper(torch.nn.Module):
    def __init__(self, model):
        super().__init__()
        self.vel = model.velocityPredictor
        self.of = model.refinedOFPredictor

    def forward(self, attr: torch.Tensor):
        return self.vel(attr), self.of(attr)


def export_model(output_dir: Path, opset: int = 18) -> None:
    torch.manual_seed(0)
    np.random.seed(0)
    output_dir.mkdir(parents=True, exist_ok=True)

    model, conf_path, ckpt_path = load_upstream_model()
    print(f"Verified upstream 2.0.conf ({sha256_file(conf_path)}) and 2.0.pt ({sha256_file(ckpt_path)})")

    # Reshape 5D SDPA into mathematically identical 4D SDPA for ONNX export,
    # and bypass training-only gradient checkpointing during inference tracing.
    orig_sdpa = F.scaled_dot_product_attention
    orig_ckpt = torch.utils.checkpoint.checkpoint

    def sdpa_4d(q, k, v, *args, **kwargs):
        if q.ndim == 5:
            b, x, h, length, d = q.shape
            r = lambda t: t.reshape(b * x, h, length, d)
            return orig_sdpa(r(q), r(k), r(v), *args, **kwargs).reshape(b, x, h, length, d)
        return orig_sdpa(q, k, v, *args, **kwargs)

    F.scaled_dot_product_attention = sdpa_4d
    torch.nn.functional.scaled_dot_product_attention = sdpa_4d
    torch.utils.checkpoint.checkpoint = lambda fn, *args, **kwargs: fn(*args)

    try:
        with torch.no_grad():
            main = MainWrapper(model).eval()
            sample_feat = torch.randn(1, 64, 229, 6)
            raw_main = output_dir / "_transkun_raw.onnx"
            main_path = output_dir / "transkun.onnx"
            torch.onnx.export(
                main,
                (sample_feat,),
                str(raw_main),
                opset_version=opset,
                input_names=["featuresBatch"],
                output_names=["S", "ctx"],
                dynamic_axes={
                    "featuresBatch": {1: "T"},
                    "S": {0: "T", 1: "T"},
                    "ctx": {1: "T"},
                },
            )
            consolidate_onnx(raw_main, main_path)

            heads = HeadWrapper(model).eval()
            sample_attr = torch.randn(7, 768)
            raw_heads = output_dir / "_transkun_heads_raw.onnx"
            heads_path = output_dir / "transkun-heads.onnx"
            torch.onnx.export(
                heads,
                (sample_attr,),
                str(raw_heads),
                opset_version=opset,
                input_names=["attr"],
                output_names=["velLogits", "ofRaw"],
                dynamic_axes={
                    "attr": {0: "N"},
                    "velLogits": {0: "N"},
                    "ofRaw": {0: "N"},
                },
            )
            consolidate_onnx(raw_heads, heads_path)

            # Extract frozen front-end tables directly from the loaded checkpoint.
            fe = model.framewiseFeatureExtractor
            freq2mels = fe.freq2mels.detach().cpu().numpy().astype("<f4")
            assert freq2mels.shape == (2049, 229)
            (output_dir / "freq2mels.f32").write_bytes(freq2mels.tobytes())

            spec = fe.spectrogramExtractor
            extra = spec.winGen.get().t()
            windows = torch.cat([spec.win.unsqueeze(0), extra], dim=0).detach().cpu().numpy().astype("<f4")
            assert windows.shape == (6, 4096)
            (output_dir / "windows.f32").write_bytes(windows.tobytes())

            symbols = np.array(model.targetMIDIPitch, dtype="<i4")
            assert symbols.shape == (90,)
            (output_dir / "symbols.i32").write_bytes(symbols.tobytes())
    finally:
        F.scaled_dot_product_attention = orig_sdpa
        torch.nn.functional.scaled_dot_product_attention = orig_sdpa
        torch.utils.checkpoint.checkpoint = orig_ckpt

    for name in ("freq2mels.f32", "symbols.i32", "transkun-heads.onnx", "transkun.onnx", "windows.f32"):
        p = output_dir / name
        print(f"  {name}: {p.stat().st_size} bytes sha256={sha256_file(p)}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--opset", type=int, default=18)
    args = parser.parse_args()
    export_model(args.output, args.opset)


if __name__ == "__main__":
    main()
