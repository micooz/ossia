# Export and check Transkun v2

The [Ossia release](https://huggingface.co/ossia-music/transkun-onnx) uses an
independent self-contained FP32 ONNX opset-18 export built directly from the
official [`Yujia-Yan/Transkun`](https://github.com/Yujia-Yan/Transkun) v2.0.1
package (`pretrained/2.0.conf` and `pretrained/2.0.pt`, MIT, 0.984 MAESTRO note
F1).

Run these commands from the repository root (or from the directory containing
`scripts/`). `export.py` verifies the SHA-256 hashes of `2.0.conf` and `2.0.pt`
against `checkpoints.json` before exporting both graphs and extracting the
frozen front-end tables.

```sh
python3.13 -m venv /tmp/transkun-export-venv
/tmp/transkun-export-venv/bin/pip install -r packages/ossia-models/src/transkun/scripts/requirements.lock
/tmp/transkun-export-venv/bin/python packages/ossia-models/src/transkun/scripts/export.py \
  --output /tmp/transkun-export
/tmp/transkun-export-venv/bin/python packages/ossia-models/src/transkun/scripts/validate.py \
  --output /tmp/transkun-export \
  --report /tmp/transkun-export/validation.json
```

`validate.py` verifies `freq2mels.f32`, `windows.f32` and `symbols.i32`
byte-for-byte against the loaded PyTorch checkpoint, checks both ONNX graphs
with `onnx.checker`, and compares ONNX Runtime CPU outputs against unmodified
PyTorch across dynamic lengths `T = 64, 200, 691` and head batch sizes
`N = 1, 16, 128` (requiring `corr >= 0.9999`, `rel <= 1e-4` and 100% velocity
argmax agreement; observed `corr = 1.000000`, `rel <= 5.04e-5`).

## Bundle files

| File                  | Shape / Role                                                                  |
| --------------------- | ----------------------------------------------------------------------------- |
| `transkun.onnx`       | `featuresBatch [1, T, 229, 6]` → `S [T, T, 90]`, `ctx [90, T, 256]`           |
| `transkun-heads.onnx` | `attr [N, 768]` → `velLogits [N, 128]`, `ofRaw [N, 4]`                        |
| `freq2mels.f32`       | `[2049, 229]` little-endian FP32 mel filterbank (30–8000 Hz)                  |
| `windows.f32`         | `[6, 4096]` little-endian FP32 analysis windows (1 Hann + 5 learned Gaussian) |
| `symbols.i32`         | `[90]` little-endian INT32 symbol map (`[-64, -67, 21..108]`)                 |

The Rust adapter handles 44.1 kHz mono resampling, 16 s / 8 s segment stitching,
multi-window log-mel front end, Neural Semi-CRF backward Viterbi decoding,
ContinuousBernoulli sub-frame onset/offset refinement, overlap resolution and
MIDI writing.
