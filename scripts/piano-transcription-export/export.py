#!/usr/bin/env python3
"""Export the official note and pedal checkpoint as an Ossia-compatible ONNX model."""
import argparse
import hashlib
from pathlib import Path

import torch
from piano_transcription_inference import config
from piano_transcription_inference.models import Note_pedal

CHECKPOINT_SHA256 = "c3fa9730725bf4a762f1c14bc80cd5986eacda01b026f5a4a2525cd607876141"
OUTPUTS = (
    "reg_onset_output", "reg_offset_output", "frame_output", "velocity_output",
    "reg_pedal_onset_output", "reg_pedal_offset_output", "pedal_frame_output",
)


class PianoModel(torch.nn.Module):
    def __init__(self, model):
        super().__init__()
        self.model = model

    def forward(self, waveform):
        result = self.model(waveform)
        return tuple(result[name] for name in OUTPUTS)


def load_checkpoint(path):
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    if digest != CHECKPOINT_SHA256:
        raise ValueError(f"unexpected checkpoint SHA-256: {digest}")
    model = Note_pedal(frames_per_second=config.frames_per_second, classes_num=config.classes_num)
    state = torch.load(path, map_location="cpu", weights_only=True)
    model.load_state_dict(state["model"], strict=True)
    return PianoModel(model.eval()).eval()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("checkpoint", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    torch.set_num_threads(4)
    torch.manual_seed(0)
    model = load_checkpoint(args.checkpoint)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with torch.inference_mode():
        torch.onnx.export(model, (torch.zeros(1, 160000),), str(args.output),
            input_names=["waveform"], output_names=list(OUTPUTS), opset_version=17,
            do_constant_folding=True, dynamo=False)
    print(args.output.name, args.output.stat().st_size,
          hashlib.sha256(args.output.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
