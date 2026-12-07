#!/usr/bin/env python3
"""Compare explicit-cache ONNX decoder to the official streaming decoder."""
import argparse
import time
from pathlib import Path
import numpy as np
import onnxruntime as ort
import torch
from safetensors.torch import load_file
from muscriptor.modules.streaming import init_states, increment_steps
from muscriptor.transcription_model import _build_model, _CONFIGS, _remap_single_codebook_keys

p = argparse.ArgumentParser()
p.add_argument('variant', choices=('small','medium'))
p.add_argument('weights', type=Path)
p.add_argument('onnx', type=Path)
p.add_argument('--tolerance', type=float, default=1e-4)
a = p.parse_args()
torch.set_num_threads(4)
torch.manual_seed(20261207)
cfg = _CONFIGS[a.variant]
model = _build_model(torch.device('cpu'), cfg).eval()
model.load_state_dict(_remap_single_codebook_keys(load_file(str(a.weights))), strict=True)
options = ort.SessionOptions()
options.intra_op_num_threads = 4
options.inter_op_num_threads = 1
sess = ort.InferenceSession(str(a.onnx), sess_options=options, providers=['CPUExecutionProvider'])
print('inputs', [(x.name, x.type, x.shape) for x in sess.get_inputs()], flush=True)
token = torch.tensor([[cfg.card]], dtype=torch.int64)
prefix = torch.randn(1, 3, cfg.dim)
k = np.zeros((cfg.num_layers, 1, cfg.num_heads, 0, cfg.dim // cfg.num_heads), dtype=np.float32)
v = k.copy()
states = init_states(model, 1, 32)
with torch.inference_mode():
    for step in range(4):
        current_prefix = prefix if step == 0 else prefix[:, :0]
        start = time.perf_counter()
        ref = model(token, {'condition': (prefix, None)} if step == 0 else {}, first_step=step == 0, model_state=states)
        official_time = time.perf_counter() - start
        start = time.perf_counter()
        output, k, v = sess.run(None, {'tokens': token.numpy(), 'prefix': current_prefix.numpy(), 'past_k': k, 'past_v': v})
        ort_time = time.perf_counter() - start
        err = float(np.max(np.abs(output - ref.numpy())))
        print('step', step, 'max_abs', err, 'reference_token', int(ref.numpy()[:, -1, :1393].argmax()), 'onnx_token', int(output[:, -1, :1393].argmax()), 'torch_seconds', official_time, 'ort_seconds', ort_time, flush=True)
        if not np.isfinite(output).all() or err > a.tolerance:
            raise ValueError('decoder mismatch')
        increment_steps(model, states, token.shape[1] + current_prefix.shape[1])
        token = torch.from_numpy(np.argmax(ref.numpy()[:, -1, :1393], axis=-1).reshape(1,1))
