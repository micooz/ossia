#!/usr/bin/env python3
"""Export the official Beat This! final0 checkpoint for Ossia's ONNX interface."""
import argparse
import hashlib
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F
from beat_this.inference import load_model
from beat_this.preprocessing import LogMelSpect

CHECKPOINT_SHA256 = "8c328b45f59d8dd3dff219253ff6a8d6482be57d0133a29140e2febbf8eb8331"


class BeatModel(torch.nn.Module):
    def __init__(self, model):
        super().__init__()
        self.model = model

    def forward(self, mel):
        outputs = self.model(mel)
        return outputs["beat"], outputs["downbeat"]


class LogMel(torch.nn.Module):
    """Real-valued DFT equivalent to the official centered STFT frontend."""
    def __init__(self, official):
        super().__init__()
        spec = official.spect_class
        n = spec.spectrogram.n_fft
        window = spec.spectrogram.window
        k = torch.arange(n // 2 + 1, dtype=torch.float64).unsqueeze(1)
        t = torch.arange(n, dtype=torch.float64).unsqueeze(0)
        angle = 2 * torch.pi * k * t / n
        kernels = torch.cat([torch.cos(angle), -torch.sin(angle)], dim=0)
        self.register_buffer("kernels", (kernels * window.double() / n**0.5).float().unsqueeze(1))
        self.register_buffer("mel_filter", spec.mel_scale.fb)
        self.n = n
        self.hop = spec.spectrogram.hop_length
        self.multiplier = official.log_multiplier

    def forward(self, audio):
        padded = F.pad(audio.unsqueeze(1), (self.n // 2, self.n // 2), mode="reflect")
        transformed = F.conv1d(padded, self.kernels, stride=self.hop)
        real, imag = transformed.split(self.n // 2 + 1, dim=1)
        magnitude = torch.sqrt(real * real + imag * imag)
        return torch.log1p(self.multiplier * (magnitude.transpose(1, 2) @ self.mel_filter))[0]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("checkpoint", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    digest = hashlib.sha256(args.checkpoint.read_bytes()).hexdigest()
    if digest != CHECKPOINT_SHA256:
        raise ValueError(f"unexpected checkpoint SHA-256: {digest}")
    args.output.mkdir(parents=True, exist_ok=True)
    torch.manual_seed(20261207)
    torch.set_num_threads(4)
    official = LogMelSpect().eval()
    frontend = LogMel(official).eval()
    model = BeatModel(load_model(str(args.checkpoint))).eval()
    with torch.inference_mode():
        torch.onnx.export(frontend, (torch.randn(1, 22050),), str(args.output / "logmel.onnx"),
                          input_names=["audio"], output_names=["mel"], opset_version=17,
                          dynamic_axes={"audio": {1: "samples"}, "mel": {0: "frames"}}, dynamo=False)
        torch.onnx.export(model, (torch.randn(1, 512, 128),), str(args.output / "beat_this_final0.onnx"),
                          input_names=["mel"], output_names=["beat_logits", "downbeat_logits"],
                          opset_version=17, dynamic_axes={"mel": {1: "frames"},
                          "beat_logits": {1: "frames"}, "downbeat_logits": {1: "frames"}}, dynamo=False)
    for path in sorted(args.output.glob("*.onnx")):
        print(path.name, path.stat().st_size, hashlib.sha256(path.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
