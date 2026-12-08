# Piano Transcription ONNX export

Exports the official `Note_pedal` checkpoint using `piano-transcription-inference==0.0.6` and the exact dependency versions in `requirements.lock`. Python 3.11 on macOS arm64 was used for the export experiment. The exporter verifies the checkpoint SHA-256 before loading it with `weights_only=True`, then loads both note and pedal models in strict mode.

```sh
python3.11 -m venv /tmp/piano-export-venv
/tmp/piano-export-venv/bin/pip install -r packages/ossia-models/src/mobimml_piano/scripts/requirements.lock
curl -fL 'https://zenodo.org/record/4034264/files/CRNN_note_F1%3D0.9677_pedal_F1%3D0.9186.pth?download=1' -o /tmp/piano-checkpoint.pth
/tmp/piano-export-venv/bin/python packages/ossia-models/src/mobimml_piano/scripts/export.py /tmp/piano-checkpoint.pth /tmp/piano-onnx/piano_transcription.onnx
```

The model takes a fixed FP32 `[1, 160000]` 16 kHz mono waveform and returns the seven named note and pedal tensors expected by the Ossia worker. The export uses ONNX opset 17 and fixed batch and input lengths.

To compare official PyTorch, the new export and the [existing community ONNX](https://huggingface.co/LanOss/mobimml-piano-transcription/tree/7dff58faf160d4c0bf13be48e30e614faecdba72), provide a mono 16 kHz WAV of at least 20 seconds:

```sh
/tmp/piano-export-venv/bin/python packages/ossia-models/src/mobimml_piano/scripts/validate.py /tmp/piano-checkpoint.pth /tmp/piano-onnx/piano_transcription.onnx /tmp/community/piano_transcription.onnx /tmp/audio.wav --output /tmp/piano-validation.json
```

The script verifies shapes, finite values and tensor errors on silence, a padded short excerpt and two 10-second excerpts. It reports warm CPU inference timings for all three implementations. Model outputs require overlap handling and postprocessing before generating MIDI.

The [published model](https://huggingface.co/ossia-music/piano-transcription-onnx) includes validation results and platform limitations.

The checkpoint is marked CC BY 4.0 in its [Zenodo record](https://zenodo.org/records/4034264). The official training documentation identifies MAESTRO v2, whose dataset license is CC BY-NC-SA 4.0. The legal relationship between the dataset's terms and model redistribution and commercial use requires further clarification; an open checkpoint license alone does not establish all third-party rights.
