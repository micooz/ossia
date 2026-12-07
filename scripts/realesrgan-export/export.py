#!/usr/bin/env python3
"""Export upstream RealESRGAN checkpoint with fixed BasicSR source."""
import argparse
import ast
import hashlib
from pathlib import Path

import onnx
import torch
from torch import nn
from torch.nn import functional as F
from torch.nn import init

SOURCES = {
    'checkpoint_2': '49fafd45f8fd7aa8d31ab2a22d14d91b536c34494a5cfe31eb5d89c2fa266abb',
    'checkpoint_4': '4fa0d38905f75ac06eb49a7951b426670021be3018265fd191d2125df9d682f1',
    'rrdbnet_arch.py': '6aa8eb3f77e918b90eeff4ebfaf8745abe0c40eb8fcc03abbc1928693d70ab58',
    'arch_util.py': 'be2cec6482fba5455cc1f03ff40da84a89e27feadf886018a4fa7b97b8a1bb55',
}


def verify(path, expected):
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    if digest != expected:
        raise ValueError(f'unexpected SHA-256 for {path.name}: {digest}')


def load_model(checkpoint, source_dir, scale):
    verify(checkpoint, SOURCES[f'checkpoint_{scale}'])
    for name in ('rrdbnet_arch.py', 'arch_util.py'):
        verify(source_dir / name, SOURCES[name])
    tree = ast.parse((source_dir / 'arch_util.py').read_text())
    names = {'default_init_weights', 'make_layer', 'pixel_unshuffle'}
    nodes = [node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name in names]
    if {node.name for node in nodes} != names:
        raise ValueError('missing upstream BasicSR helpers')
    namespace = dict(torch=torch, nn=nn, F=F, init=init)
    exec(compile(ast.Module(body=nodes, type_ignores=[]), 'arch_util.py', 'exec'), namespace)

    class Registry:
        def register(self):
            return lambda item: item

    namespace['ARCH_REGISTRY'] = Registry()
    source = (source_dir / 'rrdbnet_arch.py').read_text()
    source = '\n'.join(line for line in source.splitlines()
                       if not line.startswith('from basicsr.') and not line.startswith('from .arch_util'))
    exec(compile(source, 'rrdbnet_arch.py', 'exec'), namespace)
    model = namespace['RRDBNet'](num_in_ch=3, num_out_ch=3, num_feat=64,
                                  num_block=23, num_grow_ch=32, scale=scale).eval()
    state = torch.load(checkpoint, map_location='cpu', weights_only=True)
    model.load_state_dict(state['params_ema'], strict=True)
    return model


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('checkpoint', type=Path)
    parser.add_argument('basicsr_sources', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--scale', type=int, choices=(2, 4), required=True)
    args = parser.parse_args()
    torch.set_num_threads(4)
    torch.manual_seed(20261207)
    model = load_model(args.checkpoint, args.basicsr_sources, args.scale)
    args.output.mkdir(parents=True, exist_ok=True)
    x = torch.rand(1, 3, 16, 18)
    dynamic = {'input': {0: 'batch', 2: 'height', 3: 'width'},
               'output': {0: 'batch', 2: f'height_x{args.scale}', 3: f'width_x{args.scale}'}}
    name = f'realesrgan_x{args.scale}_fp32.onnx'
    path = args.output / name
    with torch.inference_mode():
        torch.onnx.export(model, x, str(path), input_names=['input'], output_names=['output'],
                          dynamic_axes=dynamic, opset_version=17, dynamo=False)
    onnx.checker.check_model(str(path))
    print(name, path.stat().st_size, hashlib.sha256(path.read_bytes()).hexdigest(), flush=True)



if __name__ == '__main__':
    main()
