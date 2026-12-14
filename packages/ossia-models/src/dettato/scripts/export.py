"""Ossia FP32 exports from KobiMusic Dettato 2.0.1.

Adapted from fpp-ableton's Apache-2.0 exporters. See NOTICE.
Uses verified local weights, a single tapped transcriber and pre-normalized
drum inputs for bounded, overlapping inference on long recordings.
"""

import hashlib
import os
import json
import subprocess
import sys
import argparse
import math
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F
from torch import nn

WIN_SAMPLES = 128_000  # 8 s at 16 kHz
HEADS = ("onset", "frame", "offset", "onset2", "frame2", "offset2")


def _dft_kernel(n_fft: int, window: torch.Tensor) -> torch.Tensor:
    """Conv1d weights [2*(n_fft//2+1), 1, n_fft]: real parts then imaginary parts of the windowed DFT."""
    n = torch.arange(n_fft, dtype=torch.float64)
    k = torch.arange(n_fft // 2 + 1, dtype=torch.float64)
    ang = 2 * math.pi * k[:, None] * n[None, :] / n_fft
    w = window.double()
    return torch.cat([w * torch.cos(ang), -w * torch.sin(ang)], 0).float().unsqueeze(1)


class TranscriberGraph(nn.Module):
    def __init__(self, model):
        super().__init__()
        self.model = model

    def forward(self, audio):
        taps: dict = {}
        res = self.model(audio, taps)
        maps = torch.stack([torch.sigmoid(res[k]) for k in HEADS], 1)  # [B, 6, T, 88]
        return maps, taps["hidden"], taps["stem"]


def load_transcriber():
    from dettato import hub
    from dettato.transcriber.model import LaneNet

    cfg = hub.load_config("transcriber")
    cfg["model"]["gru_bf16"] = False
    model = LaneNet(**cfg["model"])
    model.load_state_dict(hub.load_state("transcriber"))
    model.eval()
    return model, cfg


def export_transcriber(out: Path, opset: int) -> None:
    out.mkdir(parents=True, exist_ok=True)
    model, _ = load_transcriber()
    patch_frontend_hcqt(model.front)
    audio = torch.randn(1, WIN_SAMPLES) * 0.1
    torch.onnx.export(
        TranscriberGraph(model).eval(),
        (audio,),
        str(out / "transcriber-taps.onnx"),
        opset_version=opset,
        dynamo=False,
        input_names=["audio"],
        output_names=["maps", "hidden", "stem"],
    )


def _trim_kernel(n_fft: int, fb: np.ndarray):
    """DFT conv kernel restricted to the FFT bins the filterbank actually reads, plus the matching filterbank."""
    used = np.nonzero((fb > 0).any(0))[0]
    lo, hi = int(used.min()), int(used.max()) + 1
    win = torch.hann_window(n_fft)
    n = torch.arange(n_fft, dtype=torch.float64)
    k = torch.arange(lo, hi, dtype=torch.float64)
    ang = 2 * math.pi * k[:, None] * n[None, :] / n_fft
    w = win.double()
    kern = torch.cat([w * torch.cos(ang), -w * torch.sin(ang)], 0).float().unsqueeze(1)
    return kern, torch.from_numpy(fb[:, lo:hi].copy())


class DrumFront(nn.Module):
    """Mono audio -> (T, 280) log features [lo | hi | cq], same maths as dettato.drums.features."""

    def __init__(self):
        super().__init__()
        import importlib

        F_ = importlib.import_module(
            "dettato.drums.features"
        )  # (the package re-exports a function of that name)

        self.floor = F_.FLOOR
        specs = {
            "lo": (512, 160, F_.mel_filterbank(16000, 512, F_.N_LO, 20.0, 7800.0)),
            "hi": (1411, 441, F_.mel_filterbank(F_.SR, 1411, F_.N_HI, 7800.0, 20000.0)),
            "cq": (F_.CQ_NFFT, 160, F_.logfreq_filterbank()),
        }
        self.cfg = {}
        for name, (n_fft, hop, fb) in specs.items():
            kern, fbt = _trim_kernel(n_fft, fb)
            self.register_buffer(f"k_{name}", kern)
            self.register_buffer(f"fb_{name}", fbt)
            self.cfg[name] = (n_fft, hop, fbt.shape[1])

    def _spec(self, x, name):
        n_fft, hop, nb = self.cfg[name]
        z = F.pad(x.unsqueeze(1), (n_fft // 2, n_fft // 2))
        s = F.conv1d(z, getattr(self, f"k_{name}"), stride=hop)  # [1, 2*nb, frames]
        p = s[:, :nb] ** 2 + s[:, nb:] ** 2
        return torch.log(torch.matmul(getattr(self, f"fb_{name}"), p) + self.floor)[
            0
        ].T  # [frames, bands]

    def forward(self, audio44, audio16, frames):
        a44, a16 = audio44, audio16
        lo, hi, cq = self._spec(a16, "lo"), self._spec(a44, "hi"), self._spec(a16, "cq")
        return torch.cat([lo[:frames], hi[:frames], cq[:frames]], 1)[None]


class DrumsGraph(nn.Module):
    def __init__(self, kit, experts):
        super().__init__()
        self.front = DrumFront()
        self.kit = kit
        self.experts = nn.ModuleList(experts)

    def forward(self, audio44, audio16, frames):
        x = self.front(audio44, audio16, frames)
        t2 = x.shape[1] // 2 * 2
        x = x[:, :t2]
        zk, vk = self.kit(x[..., :160], long_above=10**9)
        routers, drums, timps, vels = [], [], [], []
        for ex in self.experts:
            o = ex(x, chunk=10**9)
            routers.append(torch.sigmoid(o["router"][0]))
            drums.append(torch.sigmoid(o["drum"][0]))
            timps.append(torch.sigmoid(o["timpani"][0]))
            vels.append(torch.sigmoid(o["velocity"][0]))
        n = drums[0].shape[0]
        return (
            torch.stack(routers).mean(),
            torch.sigmoid(zk)[:, :n],
            torch.sigmoid(vk)[:, :n],
            torch.stack(drums).mean(0)[None],
            torch.stack(timps).mean(0)[None],
            torch.stack(vels).mean(0)[None],
        )


def load_drums():
    from dettato import hub
    from dettato.drums.infer import DrumTranscriber

    d = DrumTranscriber(hub.load_config("drums"), hub.load_state("drums"), "cpu")
    return d


def export_drums(out: Path, opset: int) -> None:
    out.mkdir(parents=True, exist_ok=True)
    d = load_drums()
    g = DrumsGraph(d.kit, d.experts).eval()
    n16 = 16000 * 6
    n44 = int(n16 * 44100 / 16000)
    a44 = torch.randn(1, n44) * 0.1
    a16 = torch.randn(1, n16) * 0.1
    frames = torch.tensor(n16 // 160)
    torch.onnx.export(
        g,
        (a44, a16, frames),
        str(out / "drums.onnx"),
        opset_version=opset,
        dynamo=False,
        input_names=["audio44", "audio16", "frames"],
        output_names=["router", "kit", "kit_vel", "drum", "timpani", "vel"],
        dynamic_axes={
            "audio44": {1: "n44"},
            "audio16": {1: "n16"},
            "kit": {1: "t"},
            "kit_vel": {1: "t"},
            "drum": {1: "t"},
            "timpani": {1: "t"},
            "vel": {1: "t"},
        },
    )
    print("exported", out / "drums.onnx")


# ─── grouper ──────────────────────────────────────────────────────────────────

GROUP_AUDIO = int(round((0.5 + 24.0 + 1.0) * 16000))  # 408000
GROUP_NOTES = 768


def _patch_grouper(model):
    """ONNX-friendly replacements: DFT-conv STFT in the HCQT, FIR PCEN smoother, functional note rasters."""
    import dettato.grouper.front as FR
    import dettato.grouper.model as GM

    patch_frontend_hcqt(model.front.h)

    def pcen(X, s=0.025, alpha=0.98, delta=2.0, r=0.5, eps=1e-6, K=200):
        B, Cc, T, Fq = X.shape
        E = torch.exp(X.float()).permute(0, 1, 3, 2)  # [B, C, F, T]
        k = s * (1 - s) ** torch.arange(K, dtype=torch.float32)
        flat = F.pad(E.reshape(-1, 1, T), (K - 1, 0))
        M = F.conv1d(flat, k.flip(0).view(1, 1, K)).reshape(B, Cc, Fq, T).clamp(min=0)
        out = (E / (eps + M) ** alpha + delta) ** r - delta**r
        return torch.log(out + 1e-4).permute(0, 1, 3, 2)

    FR.pcen = pcen

    def rasters(notes, mask, Tq, P, fps, pad0=FR.PAD0):
        B, N = mask.shape
        on = ((notes[..., 0] + pad0) * fps).long().clamp(0, Tq - 1)
        off = torch.maximum(((notes[..., 1] + pad0) * fps).long().clamp(max=Tq), on + 1)
        lane = (notes[..., 2].round().long() - 21).clamp(0, P - 1)
        mk = mask.float()
        io, ie = on * P + lane, off * P + lane
        size = (Tq + 1) * P
        z = torch.zeros(B, size)
        r0 = z.scatter_add(1, io, mk)
        r1 = z.scatter_add(1, io, mk).scatter_add(1, ie, -mk)
        r2 = z.scatter_add(1, io, mk * FR.note_conf(notes))
        r3 = z.scatter_add(1, io, mk * (notes[..., 3] > 0.5).float())
        R = torch.stack([r0, r1, r2, r3], 1).view(B, 4, Tq + 1, P)
        out = torch.stack([R[:, 0], R[:, 1].cumsum(1), R[:, 2], R[:, 3]], 1)[:, :, :Tq]
        return out, on, off, lane

    FR.rasters = rasters
    GM.FR.rasters = rasters  # model.py calls FR.rasters


def patch_frontend_hcqt(front) -> None:
    """Same DFT-conv replacement as patch_frontend, for any HCQT instance."""
    from dettato.transcriber.frontend import HOP

    kernels = {front.n_fft: _dft_kernel(front.n_fft, front.win)}
    for i, nf in enumerate(front.extra):
        kernels[nf] = _dft_kernel(nf, getattr(front, f"win_x{i}"))

    def _pow(audio, n_fft, win):
        x = F.pad(audio.unsqueeze(1), (n_fft // 2, n_fft // 2))
        spec = F.conv1d(x, kernels[n_fft], stride=HOP)
        half = n_fft // 2 + 1
        return spec[:, :half] ** 2 + spec[:, half:] ** 2

    front._pow = _pow


class GrouperGraph(nn.Module):
    def __init__(self, model):
        super().__init__()
        self.model = model

    def forward(self, audio, notes, mask, feat):
        o = self.model(
            {"audio": audio, "notes": notes, "mask": mask > 0.5, "feat": feat}
        )
        return o["inst"], o["emb"], o["h"]


def load_grouper():
    from dettato import hub
    from dettato.grouper.model import NoteNet

    cfg = hub.load_config("grouper")
    model = NoteNet(**cfg["model"])
    model.load_state_dict(hub.load_state("grouper"))
    return model.eval(), cfg


def export_grouper(out: Path, opset: int) -> None:
    out.mkdir(parents=True, exist_ok=True)
    model, _ = load_grouper()
    _patch_grouper(model)
    g = GrouperGraph(model).eval()
    n = 40
    notes = torch.zeros(1, GROUP_NOTES, 12)
    notes[0, :, 2] = 60.0
    on = torch.sort(torch.rand(n) * 20)[0]
    notes[0, :n, 0] = on
    notes[0, :n, 1] = on + 0.4
    notes[0, :n, 2] = torch.randint(40, 90, (n,)).float()
    notes[0, :n, 4:12] = torch.rand(n, 8)
    mask = torch.zeros(1, GROUP_NOTES)
    mask[0, :n] = 1
    audio = torch.randn(1, GROUP_AUDIO) * 0.1
    feat = torch.randn(1, GROUP_NOTES, 3, 368)
    torch.onnx.export(
        g,
        (audio, notes, mask, feat),
        str(out / "grouper.onnx"),
        opset_version=opset,
        dynamo=False,
        input_names=["audio", "notes", "mask", "feat"],
        output_names=["inst", "emb", "h"],
    )
    print("exported", out / "grouper.onnx")


def export_evidence(out, opset):
    from dettato import hub
    from dettato.evidence.model import (
        Repairer,
        fourier,
        context_features,
        grid_features,
    )

    cfg, state = hub.load_config("evidence"), hub.load_state("evidence")
    rep = Repairer(**cfg["model"])
    rep.load_state_dict(state)
    rep.eval()

    class Wrap(nn.Module):
        def __init__(self, r):
            super().__init__()
            self.r = r

        def forward(self, inst, pitch, vel, on, dur, ev, ctx, grid):
            e = self.r.emb
            drum = (inst == 128).long()
            x = e.inst(inst) + e.pitch(pitch + 128 * drum) + e.vel(vel // 8)
            ld = torch.log(dur.clamp(min=1e-4))
            c = [
                fourier(on, 12, 0.01, 32.0),
                fourier(ld, 12, 0.04, 40.0),
                fourier(on + dur, 12, 0.01, 32.0),
                (ld[..., None] + 3) / 3,
                dur[..., None].clamp(max=8) / 2,
                ctx,
                grid,
            ]
            x = e.norm(x + e.cont(torch.cat(c, -1)) + e.evm(ev))
            h = self.r.bb(x, {"on": on, "pitch": pitch, "mask": None})
            return (
                self.r.keep(h).squeeze(-1),
                self.r.don(h),
                self.r.dur(h),
                torch.stack([m(h) for m in self.r.ins], 2),
            )

    wrap = Wrap(rep).eval()

    def sample(n, seed):
        g = np.random.default_rng(seed)
        on = np.sort(g.uniform(0, 8, n)).astype(np.float32)
        b = dict(
            inst=torch.zeros(1, n, dtype=torch.long),
            pitch=torch.from_numpy(g.integers(21, 109, n))[None].long(),
            vel=torch.from_numpy(g.integers(1, 128, n))[None].long(),
            on=torch.from_numpy(on)[None],
            dur=torch.from_numpy(g.uniform(0.02, 2.0, n).astype(np.float32))[None],
            mask=torch.ones(1, n, dtype=torch.bool),
            ev=torch.from_numpy(g.normal(0, 0.5, (1, n, 769)).astype(np.float32)),
        )
        b["ctx"] = context_features(b)
        b["grid"] = grid_features(b)
        return b

    names = ["inst", "pitch", "vel", "on", "dur", "ev", "ctx", "grid"]
    b = sample(60, 0)
    ins = tuple(b[k] for k in names)
    torch.onnx.export(
        wrap,
        ins,
        str(out / "evidence.onnx"),
        input_names=names,
        output_names=["keep", "don", "dur_ratio", "ins"],
        dynamic_axes={k: {1: "n"} for k in names}
        | {"keep": {1: "n"}, "don": {1: "n"}, "dur_ratio": {1: "n"}, "ins": {1: "n"}},
        opset_version=opset,
        dynamo=False,
    )


def export_head(out_path):
    model, cfg = load_grouper()
    layers = []
    for layer in model.heads.th:
        if hasattr(layer, "weight"):
            w = layer.weight.detach().float().numpy()
            b = layer.bias.detach().float().numpy()
            layers.append(
                {
                    "out": int(w.shape[0]),
                    "in": int(w.shape[1]),
                    "w": [round(float(x), 7) for x in w.reshape(-1)],
                    "b": [round(float(x), 7) for x in b],
                }
            )
    out = {
        "window_s": cfg["window_s"],
        "window_hop": cfg["window_hop"],
        "max_notes": cfg["max_notes"],
        "decode": cfg["decode"],
        "emb": cfg["model"]["emb"],
        "d": cfg["model"]["d"],
        "th": layers,
    }
    with open(out_path, "w") as f:
        json.dump(out, f, separators=(",", ":"))
    print(out_path, [(l["out"], l["in"]) for l in layers])


SOURCE = "097b0bd3061ff367e36d4f9a1b9970aa0a62ae1a"


def configure(description):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--weights", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()

    def git(*cmd):
        return subprocess.check_output(
            ["git", "-C", str(args.source), *cmd], text=True
        ).strip()

    if git("rev-parse", "HEAD") != SOURCE or git("status", "--porcelain", "--", "src"):
        raise ValueError(f"Use a clean Dettato checkout at {SOURCE}")
    sys.path.insert(0, str(args.source.resolve() / "src"))
    os.environ["DETTATO_WEIGHTS"] = str(args.weights.resolve())
    pins = json.loads(Path(__file__).with_name("checkpoints.json").read_text())
    for repo, meta in pins.items():
        for name in ("config.json", "model.safetensors"):
            f = args.weights / repo / name
            if not f.exists():
                from huggingface_hub import hf_hub_download

                hf_hub_download(
                    "kobimusic/" + repo,
                    name,
                    revision=meta["revision"],
                    local_dir=f.parent,
                )
            if hashlib.sha256(f.read_bytes()).hexdigest() != meta[name]:
                raise ValueError(f"Checkpoint hash mismatch: {f}")
    torch.manual_seed(0)
    torch.set_num_threads(4)
    return args.output


if __name__ == "__main__":
    out = configure(__doc__)
    out.mkdir(parents=True, exist_ok=True)
    with torch.no_grad():
        for stage in (
            export_transcriber,
            export_evidence,
            export_drums,
            export_grouper,
        ):
            stage(out, 17)
        export_head(out / "grouper-head.json")
