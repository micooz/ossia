# Export and check SCNet

The [Ossia release](https://huggingface.co/ossia-music/scnet-onnx) uses an
independent FP32 ONNX opset-17 export (`scnet.onnx`) built directly from the
official [`starrytong/SCNet`](https://github.com/starrytong/SCNet) model code
and MUSDB18-HQ checkpoint (`scnet_checkpoint_musdb18.ckpt`, MIT, confirmed in
`starrytong/SCNet#35`) distributed via
`ZFTurbo/Music-Source-Separation-Training` v1.0.6.

Run these commands from the repository root (or from the directory containing
`scripts/`). Every upstream source file, config and checkpoint is verified
against the SHA-256 hashes in `checkpoints.json` before loading.

```sh
python3.13 -m venv /tmp/scnet-export-venv
/tmp/scnet-export-venv/bin/pip install -r packages/ossia-models/src/scnet/scripts/requirements.lock
/tmp/scnet-export-venv/bin/python packages/ossia-models/src/scnet/scripts/export.py \
  --weights /tmp/scnet-weights \
  --output /tmp/scnet-export
/tmp/scnet-export-venv/bin/python packages/ossia-models/src/scnet/scripts/validate.py \
  --weights /tmp/scnet-weights \
  --output /tmp/scnet-export \
  --report /tmp/scnet-export/validation.json
```

`export.py` replaces PyTorch's internal time-axis `rfft`/`irfft` in SCNet's
feature-conversion layers with exact orthogonal DFT matrix products and expands
single-group `GroupNorm(1, C)` axis by axis for float32 numerical fidelity in
ONNX Runtime.

`validate.py` checks the graph with `onnx.checker` and compares ONNX Runtime
CPU execution against a freshly loaded, unmodified upstream PyTorch `SCNet` on
silence, Gaussian noise and stereo multi-tone signals (requiring `rel <= 1e-4`
and `total_snr >= 95 dB`; observed `113.88 dB` on noise and `123.67 dB` on
stereo tones).

## Graph contract

- Input `mix_spec`: `float32 [1, 4, 2049, 476]` — 44.1 kHz stereo segment
  (485,100 samples, zero-padded to 486,400 = 475 × 1024), centered
  reflect-padded STFT (`n_fft=4096`, `hop=1024`, rectangular all-ones window,
  scaled by `1/sqrt(4096)`), channels ordered `[L_re, L_im, R_re, R_im]`.
- Output `stems_spec`: `float32 [1, 16, 2049, 476]` — 4 stems
  (`drums`, `bass`, `other`, `vocals`), each 4 channels
  `[L_re, L_im, R_re, R_im]`.
