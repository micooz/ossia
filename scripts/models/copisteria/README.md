# Copisteria ONNX export

`export.py` is adapted from MusicOCR's `scripts/models/export_copista.py` at
commit `75d48c9e6c3e5be8014cb8bdd991581eec5820b1` (MIT, copyright 2026 the
MusicOCR authors). It exports Copisteria's 28M detector and evidence model;
Copisteria and its weights are Apache-2.0, copyright 2026 KobiMusic.

The script pins Copisteria source and checkpoint revisions, verifies SHA-256,
exports three FP32 ONNX graphs and metadata, and checks their outputs against
PyTorch using synthetic inputs. It does not validate a complete OMR pipeline.

The recorded export used Python 3.11.14, torch 2.15.0, torchvision 0.29.2,
onnx 1.20.1, onnxruntime 1.23.2, numpy 2.4.6, scipy 1.17.1, pillow 13.0.0,
huggingface-hub 1.3.7, typer 0.29.3 and rich 15.0.0 on macOS arm64.

```sh
python scripts/models/copisteria/export.py --cache /tmp/copisteria-build --out /tmp/copisteria-onnx
```

The exported models use opset 17. Before updating the published model, run the
export checks, ONNX validation, and end-to-end score comparisons on supported
platforms; record any unverified behavior in the model card.
