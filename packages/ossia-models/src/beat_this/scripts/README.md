# Beat This! ONNX export

Export the official `final0` checkpoint with Python 3.11 and `requirements.lock`. The checked-out official source must be commit `b95c8ab0c58c2d9fcfd40508ae8dffbc05ac4f5c`.

```sh
git clone https://github.com/CPJKU/beat_this.git /tmp/beat-this-upstream
git -C /tmp/beat-this-upstream checkout b95c8ab0c58c2d9fcfd40508ae8dffbc05ac4f5c
curl -fL https://cloud.cp.jku.at/public.php/dav/files/7ik4RrBKTS273gp/final0.ckpt -o /tmp/final0.ckpt
python -m venv /tmp/beat-this-venv
/tmp/beat-this-venv/bin/pip install -r packages/ossia-models/src/beat_this/scripts/requirements.lock
PYTHONPATH=/tmp/beat-this-upstream /tmp/beat-this-venv/bin/python packages/ossia-models/src/beat_this/scripts/export.py /tmp/final0.ckpt /tmp/beat-this-onnx
```

The export verifies the checkpoint hash. It uses a convolutional real-valued DFT to reproduce the official log-mel frontend without unsupported complex STFT operations. Both outputs use opset 17, fixed batch size one, and dynamic time dimensions. The model is FP32.

`validate.py` compares the official PyTorch frontend and model to an Ossia export and a community export. It checks ONNX models, several dynamic lengths, numerical tolerance, and peak timestamps. Run it with two WAV paths and a directory containing the community files as `logmel.onnx` and `final0.onnx`:

```sh
PYTHONPATH=/tmp/beat-this-upstream /tmp/beat-this-venv/bin/python packages/ossia-models/src/beat_this/scripts/validate.py /tmp/final0.ckpt /tmp/beat-this-onnx /tmp/community input1.wav input2.wav --output /tmp/validation.json
```

The [published model](https://huggingface.co/ossia-music/beat-this-onnx) includes validation results and platform limitations.
