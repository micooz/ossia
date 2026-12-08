# DuET ONNX export

The exporter uses DuET source commit `ba5a21466fba4c70c60e851cff65ae47c96de963`,
the `duet-epoch83-v1` model bundle and PyTorch 2.11.0. Install the upstream
`duet-score` package and ONNX tooling in a separate Python environment, then run:

```sh
python packages/ossia-models/src/duet/scripts/export_cached.py \
  --model /path/to/model-bundle \
  --midi /path/to/performance.mid \
  --output /path/to/output
```

The MIDI supplies tracing shapes; its notes are not saved in the model. The
export writes the encoder, cross-attention projection and cached decoder used by
the Rust adapter, plus an uncached decoder for validation. ONNX dynamic-shape
tracing emits warnings; compare complete multi-window predictions against the
official PyTorch implementation for each published export and target runtime.

The upstream model weights are separately licensed under CC BY-NC 4.0. Preserve
the original attribution and license when distributing derived model files.
