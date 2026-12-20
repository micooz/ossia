# SCNet ONNX weights

Ossia hosts the verified MIT-licensed compact ONNX export at
[`ossia-music/scnet-onnx`](https://huggingface.co/ossia-music/scnet-onnx)
(revision `2ae8b2eb35e442bafc84b5d0eb5121e2d0557107`, file `scnet.int8.onnx`,
12,900,277 bytes, SHA-256
`98228931494151762a1c4ab1ec7899a894b1f81fd4a509921a9d2f9bacc50845`), mirrored
byte-for-byte from [`audiojs/scnet`](https://huggingface.co/audiojs/scnet)
(revision `e71bcdb42bce1d62b7fae25ba90fcbcf90f73f46`).

- Upstream model code and weights: [`starrytong/SCNet`](https://github.com/starrytong/SCNet)
  (MIT, weights confirmed MIT in `starrytong/SCNet#35`).
- Checkpoint source: `scnet_checkpoint_musdb18.ckpt` (SHA-256
  `1bc0d1abb20bfdf966dcd07637bafd03e4bc13653d09ef18bc9b3e342eafe2aa`) from
  `ZFTurbo/Music-Source-Separation-Training` v1.0.6 (MIT).
- Export & compaction tooling: `@audio/neural-separate`
  (`scripts/export-scnet.py --model scnet --verify` and `scripts/compact.py --model scnet`).
  Weights are stored as int8 (77/82 layers) and float16 (5 decoder tail layers)
  with constant `Cast` + `Mul` nodes that ONNX Runtime folds to float32 at load time,
  preserving 0.00 dB median SDR parity against the 42.8 MB FP32 export.

## Graph contract

- Input `mix_spec`: `float32 [1, 4, 2049, 476]` — 44.1 kHz stereo segment (485,100 samples,
  zero-padded to 486,400 = 475 * 1024), centered reflect-padded STFT (`n_fft=4096`, `hop=1024`,
  rectangular all-ones window, scaled by `1/sqrt(4096)`), channels ordered `[L_re, L_im, R_re, R_im]`.
- Output `stems_spec`: `float32 [1, 16, 2049, 476]` — 4 stems (`drums`, `bass`, `other`, `vocals`),
  each 4 channels `[L_re, L_im, R_re, R_im]`.
