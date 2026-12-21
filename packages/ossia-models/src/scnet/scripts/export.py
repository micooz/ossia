"""Export SCNet from the official PyTorch MUSDB18-HQ checkpoint to FP32 ONNX (opset 17)."""

import argparse
from collections import deque
import hashlib
import json
import math
from pathlib import Path
import sys
import urllib.request
import numpy as np
import onnx
import torch
import torch.nn as nn
import yaml

SEGMENT = 485_100
SCRIPTS_DIR = Path(__file__).resolve().parent
PINS = json.loads((SCRIPTS_DIR / "checkpoints.json").read_text())


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def ensure_file(url: str, path: Path, expected_sha256: str | None) -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.exists():
        print(f"Downloading {url}")
        tmp = path.with_suffix(path.suffix + ".part")
        urllib.request.urlretrieve(url, tmp)
        tmp.replace(path)
    actual = sha256_file(path)
    if expected_sha256 is not None and actual != expected_sha256:
        raise ValueError(
            f"SHA-256 mismatch for {path.name}: expected {expected_sha256}, got {actual}"
        )
    return path


def load_upstream_model(weights_dir: Path) -> nn.Module:
    """Download/verify pinned upstream SCNet code, config and checkpoint, then load in eval mode."""
    code_dir = weights_dir / "scnet_code" / "scnet"
    code_dir.mkdir(parents=True, exist_ok=True)
    (code_dir / "__init__.py").touch()

    repo_base = PINS["code_base_url"]
    for name, expected in PINS["code_files"].items():
        ensure_file(f"{repo_base}/{name}", code_dir / name, expected)

    ckpt_info = PINS["checkpoint"]
    cfg_info = PINS["config"]
    ckpt_path = ensure_file(
        ckpt_info["url"], weights_dir / ckpt_info["file"], ckpt_info["sha256"]
    )
    cfg_path = ensure_file(
        cfg_info["url"], weights_dir / cfg_info["file"], cfg_info["sha256"]
    )

    if str(weights_dir / "scnet_code") not in sys.path:
        sys.path.insert(0, str(weights_dir / "scnet_code"))
    sys.dont_write_bytecode = True
    from scnet.scnet import SCNet

    class TupleSafeLoader(yaml.SafeLoader):
        pass

    TupleSafeLoader.add_constructor(
        "tag:yaml.org,2002:python/tuple",
        lambda loader, node: tuple(loader.construct_sequence(node)),
    )
    cfg = yaml.load(cfg_path.read_text(), Loader=TupleSafeLoader)
    model = SCNet(**cfg["model"])
    state = torch.load(ckpt_path, map_location="cpu", weights_only=True)
    model.load_state_dict(state, strict=True)
    return model.eval()


def stft_mix(model: nn.Module, x: torch.Tensor) -> tuple[torch.Tensor, int]:
    """SCNet.forward's padding and STFT: [B, C, L] -> [B, 2C, F, T] and tail pad count."""
    hop = model.hop_length
    pad = hop - x.shape[-1] % hop
    if (x.shape[-1] + pad) // hop % 2 == 0:
        pad += hop
    x = torch.nn.functional.pad(x, (0, pad))
    b, c, length = x.shape
    z = torch.view_as_real(
        torch.stft(x.reshape(-1, length), **model.stft_config, return_complex=True)
    )
    return z.permute(0, 3, 1, 2).reshape(b, 2 * c, z.shape[1], z.shape[2]), pad


def istft_stems(model: nn.Module, y: torch.Tensor, pad: int) -> torch.Tensor:
    """SCNet.forward's iSTFT tail: [B, 2*S*C, F, T] -> [B, S, C, L]."""
    b, _, freqs, frames = y.shape
    y = torch.view_as_complex(
        y.reshape(-1, 2, freqs, frames).permute(0, 2, 3, 1).contiguous()
    )
    x = torch.istft(y, **model.stft_config)
    return x.reshape(b, len(model.sources), model.audio_channels, -1)[..., :-pad]


def dft_time(x: torch.Tensor, inverse: bool) -> torch.Tensor:
    """Replace aten::fft_rfft / irfft over time with exact orthogonal DFT matrix products."""
    t_len = x.shape[3] if not inverse else 2 * (x.shape[3] - 1)
    t = torch.arange(t_len, dtype=torch.float64)
    k = torch.arange(t_len // 2 + 1, dtype=torch.float64)
    angles = 2.0 * math.pi * k[:, None] * t[None] / t_len
    if not inverse:
        cos = (torch.cos(angles).T / math.sqrt(t_len)).to(x.dtype)
        sin = (-torch.sin(angles).T / math.sqrt(t_len)).to(x.dtype)
        return torch.cat([x @ cos, x @ sin], dim=1)
    weights = torch.full((t_len // 2 + 1, 1), 2.0, dtype=torch.float64)
    weights[0] = 1.0
    weights[-1] = 1.0
    cos = (weights * torch.cos(angles) / math.sqrt(t_len)).to(x.dtype)
    sin = (-weights * torch.sin(angles) / math.sqrt(t_len)).to(x.dtype)
    half = x.shape[1] // 2
    return x[:, :half] @ cos + x[:, half:] @ sin


def axis_group_norm(mod: nn.GroupNorm):
    """Reduce GroupNorm(1, C) statistics axis by axis to preserve float32 precision in ORT."""

    def mean_axes(x: torch.Tensor) -> torch.Tensor:
        for dim in range(x.dim() - 1, 0, -1):
            x = x.mean(dim, keepdim=True)
        return x

    def forward(x: torch.Tensor) -> torch.Tensor:
        mu = mean_axes(x)
        var = mean_axes((x - mu) ** 2)
        shape = (1, -1) + (1,) * (x.dim() - 2)
        return (x - mu) / torch.sqrt(var + mod.eps) * mod.weight.view(shape) + mod.bias.view(shape)

    return forward


class ScnetCore(nn.Module):
    """SCNet graph between STFT and iSTFT: mix_spec [1,4,2049,476] -> stems_spec [1,16,2049,476]."""

    def __init__(self, model: nn.Module):
        super().__init__()
        self.model = model
        for conv in self.model.separation_net.feature_conversion:
            conv.forward = (lambda inv: lambda x: dft_time(x, inv))(conv.inverse)
        for mod in self.model.modules():
            if isinstance(mod, nn.GroupNorm) and mod.num_groups == 1:
                mod.forward = axis_group_norm(mod)

    def forward(self, x: torch.Tensor) -> torch.Tensor:
        skips = deque()
        for layer in self.model.encoder:
            x, skip, lengths, orig = layer(x)
            skips.append((skip, lengths, orig))
        x = self.model.separation_net(x)
        for fusion, layer in self.model.decoder:
            skip, lengths, orig = skips.pop()
            x = layer(fusion(x, skip), lengths, orig)
        return x


def export_model(weights_dir: Path, output_dir: Path, opset: int = 17) -> Path:
    torch.manual_seed(0)
    np.random.seed(0)
    output_dir.mkdir(parents=True, exist_ok=True)
    model = load_upstream_model(weights_dir)
    core = ScnetCore(model).eval()
    sample_mix = torch.randn(1, model.audio_channels, SEGMENT)
    spec, _ = stft_mix(model, sample_mix)

    out_path = output_dir / "scnet.onnx"
    split_path = output_dir / "_scnet_raw.onnx"
    with torch.no_grad():
        torch.onnx.export(
            core,
            (spec,),
            str(split_path),
            input_names=["mix_spec"],
            output_names=["stems_spec"],
            opset_version=opset,
            dynamo=False,
        )
    graph = onnx.load(str(split_path))
    onnx.save(graph, str(out_path), save_as_external_data=False)
    split_path.unlink(missing_ok=True)
    data_sidecar = Path(str(split_path) + ".data")
    data_sidecar.unlink(missing_ok=True)
    onnx.checker.check_model(str(out_path))
    print(
        f"Exported {out_path} ({out_path.stat().st_size} bytes, sha256={sha256_file(out_path)}, spec={list(spec.shape)})"
    )
    return out_path


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--weights", type=Path, required=True, help="Directory to cache upstream weights")
    parser.add_argument("--output", type=Path, required=True, help="Directory for exported ONNX graph")
    parser.add_argument("--opset", type=int, default=17)
    args = parser.parse_args()
    export_model(args.weights, args.output, args.opset)


if __name__ == "__main__":
    main()
