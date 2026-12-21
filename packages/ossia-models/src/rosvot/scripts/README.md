# Export and check ROSVOT

The [Ossia release](https://huggingface.co/ossia-music/rosvot-onnx) uses an
independent ONNX opset-17 export built directly from the official
[`RickyL-2000/ROSVOT`](https://github.com/RickyL-2000/ROSVOT) repository
(commit `3c8332bf43adae35f6e4d64971862f2f6139b310`, MIT) and its official
`checkpoints.zip` (`rmvpe`, `rwbd`, `rosvot`).

```sh
python3.13 -m venv /tmp/rosvot-export-venv
/tmp/rosvot-export-venv/bin/pip install -r packages/ossia-models/src/rosvot/scripts/requirements.lock
git clone https://github.com/RickyL-2000/ROSVOT.git /tmp/rosvot-upstream
git -C /tmp/rosvot-upstream checkout 3c8332bf43adae35f6e4d64971862f2f6139b310
# Download and unzip official checkpoints.zip into /tmp/rosvot-weights/
/tmp/rosvot-export-venv/bin/python packages/ossia-models/src/rosvot/scripts/export.py \
  --source /tmp/rosvot-upstream \
  --weights /tmp/rosvot-weights \
  --output /tmp/rosvot-export
/tmp/rosvot-export-venv/bin/python packages/ossia-models/src/rosvot/scripts/validate.py \
  --source /tmp/rosvot-upstream \
  --weights /tmp/rosvot-weights \
  --output /tmp/rosvot-export \
  --report /tmp/rosvot-export/validation.json
```

`export.py` verifies all 5 checkpoint and config SHA-256 hashes against
`checkpoints.json`, packs large `rmvpe.onnx` weights as FP16 initializers with
load-time `Cast(FP32)` folding (halving download size from 368 MB to 181 MB
while preserving full FP32 CPU execution and `corr = 1.000000`), keeps `rwbd`,
`rosvot-encoder` and `rosvot-pitch` in FP32, and exports exact librosa-matching
HTK and Slaney mel filterbanks.

## Bundle files

| File                  | Role                                                                                    |
| --------------------- | --------------------------------------------------------------------------------------- |
| `rmvpe.onnx`          | `mel [1, 128, T]` → `hidden [1, T, 360]` (16 kHz, 100 fps F0 estimator)                 |
| `rwbd.onnx`           | `mel [1, T, 40], pitch [1, T], uv [1, T]` → `word_bd_logits [1, T]`                     |
| `rosvot-encoder.onnx` | `mel, word_bd, pitch, uv` → `feat [1, T, 256], note_bd_logits [1, T], attn [1, T, 4]`   |
| `rosvot-pitch.onnx`   | `note_aggregate [1, N, 256]` → `note_logits [1, N, 89]`                                 |
| `rmvpe-mel.f32`       | `[128, 513]` little-endian FP32 HTK mel filterbank (30–8000 Hz)                         |
| `rosvot-mel.f32`      | `[40, 257]` little-endian FP32 Slaney mel filterbank (first 40 of 80 bins, 30–12000 Hz) |
