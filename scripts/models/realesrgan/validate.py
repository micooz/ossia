#!/usr/bin/env python3
"""Compare exported Real-ESRGAN graphs with upstream PyTorch on CPU."""
import argparse
import json
import platform
import statistics
import time
from pathlib import Path

import numpy as np
import onnx
import onnxruntime as ort
import torch
from PIL import Image
from export import load_model


def session(path):
    onnx.checker.check_model(str(path), full_check=True)
    options = ort.SessionOptions()
    options.intra_op_num_threads = 4
    options.inter_op_num_threads = 1
    return ort.InferenceSession(str(path), sess_options=options, providers=['CPUExecutionProvider'])


def timed(fn):
    fn()
    elapsed = []
    for _ in range(3):
        start = time.perf_counter()
        value = fn()
        elapsed.append(time.perf_counter() - start)
    return value, statistics.median(elapsed)


def main():
    p = argparse.ArgumentParser()
    p.add_argument('checkpoint', type=Path)
    p.add_argument('sources', type=Path)
    p.add_argument('models', type=Path)
    p.add_argument('image', type=Path)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--scale', type=int, choices=(2, 4), required=True)
    args = p.parse_args()
    torch.set_num_threads(4)
    model = load_model(args.checkpoint, args.sources, args.scale)
    fp32 = session(args.models / f'realesrgan_x{args.scale}_fp32.onnx')
    for s in (fp32,):
        if s.get_inputs()[0].type != 'tensor(float)' or s.get_outputs()[0].type != 'tensor(float)':
            raise ValueError('model interface must use float32')
    rng = np.random.default_rng(20261207)
    inputs = [(f'random-{h}x{w}', rng.random((1, 3, h, w), dtype=np.float32))
              for h, w in ((16, 18), (32, 32), (64, 80))]
    image = np.asarray(Image.open(args.image).convert('RGB').crop((0, 0, 128, 128)), dtype=np.float32) / 255
    inputs.append(('image-128x128', image.transpose(2, 0, 1)[None].copy()))
    results = []
    with torch.inference_mode():
        for label, x in inputs:
            reference, rt = timed(lambda: model(torch.from_numpy(x)).numpy())
            item = {'case': label, 'shape': list(x.shape), 'pytorch_seconds': rt}
            for name, sess in [('fp32', fp32)]:
                output, seconds = timed(lambda: sess.run(['output'], {'input': x})[0])
                if output.shape != reference.shape or not np.isfinite(output).all():
                    raise ValueError(f'invalid output: {label} {name}')
                difference = np.abs(output - reference)
                item[name] = {'max_abs': float(difference.max()), 'mean_abs': float(difference.mean()),
                              'seconds': seconds}
                if item[name]['max_abs'] > 0.0001:
                    raise ValueError(f'{label} {name} accuracy limit exceeded')
            results.append(item)
            print(label, item, flush=True)
    args.output.write_text(json.dumps({'platform': platform.platform(), 'torch': torch.__version__,
                                      'onnxruntime': ort.__version__, 'threads': 4, 'cases': results}, indent=2)+'\n')


if __name__ == '__main__':
    main()
