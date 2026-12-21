"""Export official ROSVOT (RMVPE + RWBD + ROSVOT encoder & pitch head) checkpoints to ONNX (opset 17)."""

import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import sys
import types
import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper
import torch
import torch.nn as nn
import yaml

SCRIPTS_DIR = Path(__file__).resolve().parent
PINS = json.loads((SCRIPTS_DIR / "checkpoints.json").read_text())


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def verify_checkpoints(weights_dir: Path) -> None:
    for rel, info in PINS["files"].items():
        path = weights_dir / rel
        if not path.is_file():
            raise FileNotFoundError(f"Missing ROSVOT checkpoint file: {path}")
        actual = sha256_file(path)
        if actual != info["sha256"]:
            raise ValueError(
                f"SHA-256 mismatch for {rel}: expected {info['sha256']}, got {actual}"
            )


def librosa_mel_filterbank(
    sr: int, n_fft: int, n_mels: int, fmin: float, fmax: float, htk: bool = False
) -> np.ndarray:
    """Exact Slaney-normalized mel filterbank matching `librosa.filters.mel`."""
    if htk:
        hz_to_mel = lambda f: 2595.0 * np.log10(1.0 + f / 700.0)
        mel_to_hz = lambda m: 700.0 * (10.0 ** (m / 2595.0) - 1.0)
    else:
        f_sp = 200.0 / 3.0
        min_log_hz = 1000.0
        min_log_mel = min_log_hz / f_sp
        logstep = np.log(6.4) / 27.0

        def hz_to_mel(f):
            f = np.asarray(f, dtype=np.float64)
            return np.where(f >= min_log_hz, min_log_mel + np.log(np.maximum(f, 1e-12) / min_log_hz) / logstep, f / f_sp)

        def mel_to_hz(m):
            m = np.asarray(m, dtype=np.float64)
            return np.where(m >= min_log_mel, min_log_hz * np.exp(logstep * (m - min_log_mel)), f_sp * m)

    fftfreqs = np.linspace(0.0, float(sr) / 2.0, 1 + n_fft // 2, dtype=np.float64)
    mels = np.linspace(float(hz_to_mel(fmin)), float(hz_to_mel(fmax)), n_mels + 2, dtype=np.float64)
    mel_f = mel_to_hz(mels)
    fdiff = np.diff(mel_f)
    ramps = mel_f[:, None] - fftfreqs[None, :]
    weights = np.zeros((n_mels, 1 + n_fft // 2), dtype=np.float64)
    for i in range(n_mels):
        lower = -ramps[i] / fdiff[i]
        upper = ramps[i + 2] / fdiff[i + 1]
        weights[i] = np.maximum(0.0, np.minimum(lower, upper))
    enorm = 2.0 / (mel_f[2 : n_mels + 2] - mel_f[:n_mels])
    weights *= enorm[:, None]
    return weights.astype("<f4")


def load_upstream_models(source_dir: Path, weights_dir: Path):
    """Verify upstream checkpoint hashes and load unmodified RMVPE, RWBD and ROSVOT models."""
    verify_checkpoints(weights_dir)
    if str(source_dir) not in sys.path:
        sys.path.insert(0, str(source_dir))
    sys.dont_write_bytecode = True

    # Stub modules.pe.rmvpe package __init__ so we load E2E0 without requiring torchaudio/pyworld.
    rmvpe_dir = source_dir / "modules" / "pe" / "rmvpe"
    if "modules.pe" not in sys.modules:
        pkg = types.ModuleType("modules.pe")
        pkg.__path__ = [str(source_dir / "modules" / "pe")]
        sys.modules["modules.pe"] = pkg
    if "modules.pe.rmvpe" not in sys.modules:
        pkg = types.ModuleType("modules.pe.rmvpe")
        pkg.__path__ = [str(rmvpe_dir)]
        sys.modules["modules.pe.rmvpe"] = pkg

    # Stub utils.commons.gpu_mem_track (imports pynvml in training, unused on CPU).
    if "utils.commons.gpu_mem_track" not in sys.modules:
        stub = types.ModuleType("utils.commons.gpu_mem_track")
        stub.MemTracker = object
        sys.modules["utils.commons.gpu_mem_track"] = stub

    from modules.pe.rmvpe.model import E2E0
    from modules.rosvot.rosvot import MidiExtractor, WordbdExtractor

    rmvpe = E2E0(4, 1, (2, 2)).eval()
    rmvpe_ckpt = torch.load(weights_dir / "checkpoints/rmvpe/model.pt", map_location="cpu", weights_only=False)
    rmvpe.load_state_dict(rmvpe_ckpt["model"], strict=True)

    rwbd_cfg = yaml.safe_load((weights_dir / "checkpoints/rwbd/config.yaml").read_text())
    rwbd = WordbdExtractor(rwbd_cfg).eval()
    rwbd_ckpt = torch.load(weights_dir / "checkpoints/rwbd/model.pt", map_location="cpu", weights_only=False)
    rwbd.load_state_dict(rwbd_ckpt["state_dict"]["model"], strict=True)

    rosvot_cfg = yaml.safe_load((weights_dir / "checkpoints/rosvot/config.yaml").read_text())
    rosvot = MidiExtractor(rosvot_cfg).eval()
    rosvot_ckpt = torch.load(weights_dir / "checkpoints/rosvot/model.pt", map_location="cpu", weights_only=False)
    rosvot.load_state_dict(rosvot_ckpt["state_dict"]["model"], strict=True)

    return rmvpe, rwbd, rosvot, rwbd_cfg, rosvot_cfg


class RwbdWrapper(nn.Module):
    def __init__(self, model):
        super().__init__()
        self.model = model

    def forward(self, mel: torch.Tensor, pitch: torch.Tensor, uv: torch.Tensor):
        feat = self.model.run_encoder(mel=mel, pitch=pitch, uv=uv)
        feat = self.model.net(feat)
        logits = self.model.word_bd_out(feat).squeeze(-1) / self.model.word_bd_temperature
        return torch.clamp(logits, min=-16.0, max=16.0)


class RosvotEncoderWrapper(nn.Module):
    def __init__(self, model):
        super().__init__()
        self.model = model

    def forward(
        self, mel: torch.Tensor, word_bd: torch.Tensor, pitch: torch.Tensor, uv: torch.Tensor
    ):
        feat = self.model.run_encoder(mel=mel, word_bd=word_bd, pitch=pitch, uv=uv)
        feat = self.model.net(feat)
        bd_logits = self.model.note_bd_out(feat).squeeze(-1) / self.model.note_bd_temperature
        bd_logits = torch.clamp(bd_logits, min=-16.0, max=16.0)
        attn = torch.sigmoid(self.model.pitch_decoder.multihead_dot_attn(feat))
        return feat, bd_logits, attn


class RosvotPitchWrapper(nn.Module):
    def __init__(self, model):
        super().__init__()
        self.post = model.pitch_decoder.post
        self.pitch_out = model.pitch_decoder.pitch_out
        self.temp = model.pitch_decoder.pitch_temperature

    def forward(self, note_aggregate: torch.Tensor):
        return self.pitch_out(self.post(note_aggregate)) / self.temp


def pack_fp16_weights(model: onnx.ModelProto, min_elements: int = 1024) -> onnx.ModelProto:
    """Store large FP32 initializers as FP16 + Cast(FP32) so ORT folds them to FP32 at load time."""
    graph = model.graph
    new_inits = []
    cast_nodes = []
    for init in graph.initializer:
        if init.data_type == TensorProto.FLOAT:
            arr = numpy_helper.to_array(init)
            if arr.size >= min_elements and np.all(np.isfinite(arr)) and float(np.max(np.abs(arr))) < 65000.0:
                fp16_name = init.name + "__fp16"
                fp16_init = numpy_helper.from_array(arr.astype(np.float16), name=fp16_name)
                new_inits.append(fp16_init)
                cast_nodes.append(
                    helper.make_node("Cast", [fp16_name], [init.name], to=TensorProto.FLOAT)
                )
                continue
        new_inits.append(init)
    del graph.initializer[:]
    graph.initializer.extend(new_inits)
    existing_nodes = list(graph.node)
    del graph.node[:]
    graph.node.extend(cast_nodes)
    graph.node.extend(existing_nodes)
    return model


def consolidate_onnx(raw_path: Path, final_path: Path, fp16_weights: bool = False) -> None:
    graph = onnx.load(str(raw_path))
    if fp16_weights:
        graph = pack_fp16_weights(graph)
    onnx.save(graph, str(final_path), save_as_external_data=False)
    raw_path.unlink(missing_ok=True)
    Path(str(raw_path) + ".data").unlink(missing_ok=True)
    onnx.checker.check_model(str(final_path))


def export_models(source_dir: Path, weights_dir: Path, output_dir: Path, opset: int = 17, fp16_rmvpe: bool = True) -> None:
    torch.manual_seed(0)
    np.random.seed(0)
    output_dir.mkdir(parents=True, exist_ok=True)

    rmvpe, rwbd, rosvot, _, _ = load_upstream_models(source_dir, weights_dir)
    print("Verified all 5 official ROSVOT checkpoint files against checkpoints.json")

    with torch.no_grad():
        # 1. RMVPE: mel [1, 128, T] -> hidden [1, T, 360] (T must be multiple of 32)
        raw_rmvpe = output_dir / "_rmvpe_raw.onnx"
        rmvpe_path = output_dir / "rmvpe.onnx"
        sample_rmvpe_mel = torch.randn(1, 128, 128)
        torch.onnx.export(
            rmvpe,
            (sample_rmvpe_mel,),
            str(raw_rmvpe),
            opset_version=opset,
            input_names=["mel"],
            output_names=["hidden"],
            dynamic_axes={"mel": {2: "T"}, "hidden": {1: "T"}},
            dynamo=False,
        )
        consolidate_onnx(raw_rmvpe, rmvpe_path, fp16_weights=fp16_rmvpe)

        # 2. RWBD: mel [1, T, 40], pitch [1, T], uv [1, T] -> word_bd_logits [1, T] (T multiple of 16)
        raw_rwbd = output_dir / "_rwbd_raw.onnx"
        rwbd_path = output_dir / "rwbd.onnx"
        sample_mel = torch.randn(1, 128, 40)
        sample_pitch = torch.randint(1, 200, (1, 128), dtype=torch.long)
        sample_uv = torch.randint(0, 2, (1, 128), dtype=torch.long)
        torch.onnx.export(
            RwbdWrapper(rwbd).eval(),
            (sample_mel, sample_pitch, sample_uv),
            str(raw_rwbd),
            opset_version=opset,
            input_names=["mel", "pitch", "uv"],
            output_names=["word_bd_logits"],
            dynamic_axes={
                "mel": {1: "T"},
                "pitch": {1: "T"},
                "uv": {1: "T"},
                "word_bd_logits": {1: "T"},
            },
            dynamo=False,
        )
        consolidate_onnx(raw_rwbd, rwbd_path, fp16_weights=False)

        # 3. ROSVOT encoder: mel, word_bd, pitch, uv -> feat, note_bd_logits, attn
        raw_enc = output_dir / "_rosvot_enc_raw.onnx"
        enc_path = output_dir / "rosvot-encoder.onnx"
        sample_wbd = torch.zeros((1, 128), dtype=torch.long)
        sample_wbd[0, 32] = 1
        torch.onnx.export(
            RosvotEncoderWrapper(rosvot).eval(),
            (sample_mel, sample_wbd, sample_pitch, sample_uv),
            str(raw_enc),
            opset_version=opset,
            input_names=["mel", "word_bd", "pitch", "uv"],
            output_names=["feat", "note_bd_logits", "attn"],
            dynamic_axes={
                "mel": {1: "T"},
                "word_bd": {1: "T"},
                "pitch": {1: "T"},
                "uv": {1: "T"},
                "feat": {1: "T"},
                "note_bd_logits": {1: "T"},
                "attn": {1: "T"},
            },
            dynamo=False,
        )
        consolidate_onnx(raw_enc, enc_path, fp16_weights=False)

        # 4. ROSVOT pitch head: note_aggregate [1, N, 256] -> note_logits [1, N, 89]
        raw_pitch = output_dir / "_rosvot_pitch_raw.onnx"
        pitch_path = output_dir / "rosvot-pitch.onnx"
        sample_agg = torch.randn(1, 16, 256)
        torch.onnx.export(
            RosvotPitchWrapper(rosvot).eval(),
            (sample_agg,),
            str(raw_pitch),
            opset_version=opset,
            input_names=["note_aggregate"],
            output_names=["note_logits"],
            dynamic_axes={"note_aggregate": {1: "N"}, "note_logits": {1: "N"}},
            dynamo=False,
        )
        consolidate_onnx(raw_pitch, pitch_path, fp16_weights=False)

        # 5. Frozen mel filterbank tables matching librosa.filters.mel
        rmvpe_mel = librosa_mel_filterbank(16_000, 1024, 128, 30.0, 8000.0, htk=True)
        assert rmvpe_mel.shape == (128, 513)
        (output_dir / "rmvpe-mel.f32").write_bytes(rmvpe_mel.tobytes())

        rosvot_mel = librosa_mel_filterbank(24_000, 512, 80, 30.0, 12000.0, htk=False)[:40]
        assert rosvot_mel.shape == (40, 257)
        (output_dir / "rosvot-mel.f32").write_bytes(rosvot_mel.tobytes())

    for name in (
        "rmvpe-mel.f32",
        "rmvpe.onnx",
        "rosvot-encoder.onnx",
        "rosvot-mel.f32",
        "rosvot-pitch.onnx",
        "rwbd.onnx",
    ):
        p = output_dir / name
        print(f"  {name:20s}: {p.stat().st_size:11,d} bytes sha256={sha256_file(p)}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True, help="Local RickyL-2000/ROSVOT checkout")
    parser.add_argument("--weights", type=Path, required=True, help="Directory containing checkpoints/{rmvpe,rwbd,rosvot}")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--opset", type=int, default=17)
    parser.add_argument("--fp32-rmvpe", action="store_true", help="Disable FP16 weight packing for rmvpe.onnx")
    args = parser.parse_args()
    export_models(args.source, args.weights, args.output, args.opset, fp16_rmvpe=not args.fp32_rmvpe)


if __name__ == "__main__":
    main()
