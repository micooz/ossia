# Fetch and check Basic Pitch

The [Ossia release](https://huggingface.co/ossia-music/basic-pitch-onnx) mirrors
the official Apache-2.0 ONNX graph (`nmp.onnx`, 230,444 bytes, opset 15) directly
from [`spotify/basic-pitch`](https://github.com/spotify/basic-pitch) at commit
`fa5997af0a8210982619003269994a1be25eddf3`.

```sh
python3.13 -m venv /tmp/basic-pitch-venv
/tmp/basic-pitch-venv/bin/pip install -r packages/ossia-models/src/basic_pitch/scripts/requirements.lock
/tmp/basic-pitch-venv/bin/python packages/ossia-models/src/basic_pitch/scripts/fetch.py \
  --output /tmp/basic-pitch-export
/tmp/basic-pitch-venv/bin/python packages/ossia-models/src/basic_pitch/scripts/validate.py \
  --output /tmp/basic-pitch-export \
  --report /tmp/basic-pitch-export/validation.json
```

`fetch.py` checks both file size and SHA-256 against `checkpoints.json` and runs
`onnx.checker.check_model`. `validate.py` verifies ONNX Runtime CPU execution on
silence, a 440 Hz A4 tone, and a C-major triad.

## Graph contract

- **Input** `serving_default_input_2:0`: `float32 [1, 43844, 1]` — 22.05 kHz mono
  audio window (2 s minus one 256-sample hop); harmonic CQT feature extraction is
  embedded inside the ONNX graph.
- **Outputs**:
  - `StatefulPartitionedCall:1`: `note [1, 172, 88]` (frame activations, MIDI 21–108)
  - `StatefulPartitionedCall:2`: `onset [1, 172, 88]` (note onset probabilities)
  - `StatefulPartitionedCall:0`: `contour [1, 172, 264]` (3-bin-per-semitone pitch contour)
