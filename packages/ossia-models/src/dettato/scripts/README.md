# Export and check Dettato

The [Ossia release](https://huggingface.co/ossia-music/dettato-onnx) uses FP32
ONNX opset 17. Run these commands from the directory containing `scripts/`,
using Python 3.12 and a separate working directory for the checkpoints.
The first run downloads the four pinned KobiMusic checkpoints. Each run
checks the source revision and SHA-256 of every config and Safetensors file.

```sh
python3.12 -m venv .venv
. .venv/bin/activate
python -m pip install -r scripts/requirements.lock
git clone https://github.com/kobimusic/dettato upstream
git -C upstream checkout 097b0bd3061ff367e36d4f9a1b9970aa0a62ae1a
python scripts/export.py --source upstream --weights weights --output export
python scripts/validate.py --source upstream --weights weights --output export
```

The validator checks each graph with ONNX checker and compares synthetic
CPU inputs to the PyTorch networks, including variable note counts, instrument
classes, track-head parameters and two drum input lengths. Different exporter
builds may produce different file hashes. Review numerical agreement and run
end-to-end audio regressions before pinning new hashes in Ossia.

The adapter embeds the upstream instrument vocabulary. To regenerate it from
the same checkout, run the following in the adapter directory.

```sh
python - <<'PY'
import json, pathlib, runpy
i = runpy.run_path('upstream/src/dettato/grouper/instruments.py')
data = dict(programs=i['PROGRAM'].tolist(),
            names=[s.replace('_', ' ') for s in i['INSTRUMENTS']],
            credit=i['CREDIT'].tolist())
pathlib.Path('instruments.json').write_text(json.dumps(data))
PY
```
