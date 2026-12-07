#!/usr/bin/env python3
"""Weight-only FP8 E4M3FN quantization for constant MatMul weights.

DequantizeLinear restores FP32 before each MatMul. This reduces stored weights;
it does not imply FP8 arithmetic or speedup on the execution provider.
"""
import argparse
from collections import Counter
from pathlib import Path
import re
import ml_dtypes
import numpy as np
import onnx
from onnx import helper, numpy_helper, version_converter

p = argparse.ArgumentParser()
p.add_argument('input', type=Path)
p.add_argument('output', type=Path)
p.add_argument('--cast-mul', action='store_true', help='use foldable Cast and Mul instead of DequantizeLinear')
p.add_argument('--ffn-only', action='store_true', help='keep attention and output head as FP16 weights')
p.add_argument('--ffn-layers', type=int, default=24, help='quantize only the first N FFN layers')
a = p.parse_args()
model = onnx.load(str(a.input))
model = version_converter.convert_version(model, 19)
model.ir_version = max(9, model.ir_version)
weights = {n.input[1] for n in model.graph.node if n.op_type == 'MatMul' and len(n.input) == 2}
ffn_weights = set()
for node in model.graph.node:
    match = re.fullmatch(r'/linear[12](?:_(\d+))?/MatMul', node.name)
    if node.op_type == 'MatMul' and match and int(match.group(1) or 0) < a.ffn_layers:
        ffn_weights.add(node.input[1])
converted = []
extra_nodes = []
extra_initializers = []
for tensor in model.graph.initializer:
    if tensor.name not in weights or tensor.data_type != onnx.TensorProto.FLOAT or len(tensor.dims) != 2:
        converted.append(tensor)
        continue
    array = numpy_helper.to_array(tensor)
    # Preserve sensitive attention and output weights at FP16 storage precision.
    if array.shape[1] in (1393, 1395) or (a.ffn_only and tensor.name not in ffn_weights):
        name = tensor.name + '.fp16'
        extra_initializers.append(numpy_helper.from_array(array.astype(np.float16), name))
        extra_nodes.append(helper.make_node('Cast', [name], [tensor.name], name=tensor.name+'.restore', to=onnx.TensorProto.FLOAT))
        continue
    maximum = np.max(np.abs(array), axis=0)
    scale = np.where(maximum > 0, maximum / 448.0, 1.0).astype(np.float32)
    q = np.asarray(np.clip(array / scale[None, :], -448, 448), dtype=ml_dtypes.float8_e4m3fn)
    qname, sname = tensor.name + '.fp8', tensor.name + '.scale'
    extra_initializers.extend((numpy_helper.from_array(q, qname), numpy_helper.from_array(scale, sname)))
    if a.cast_mul:
        restored = tensor.name + '.unscaled'
        extra_nodes.append(helper.make_node('Cast', [qname], [restored], name=tensor.name+'.cast', to=onnx.TensorProto.FLOAT))
        extra_nodes.append(helper.make_node('Mul', [restored, sname], [tensor.name], name=tensor.name+'.scale'))
    else:
        extra_nodes.append(helper.make_node('DequantizeLinear', [qname, sname], [tensor.name], name=tensor.name+'.dequantize', axis=1))
print('FP8 weights:', sum(n.op_type == ('Mul' if a.cast_mul else 'DequantizeLinear') for n in extra_nodes), 'FP16 weights:', sum(n.op_type == 'Cast' and n.name.endswith('.restore') for n in extra_nodes), flush=True)
if not any(n.op_type == ('Mul' if a.cast_mul else 'DequantizeLinear') for n in extra_nodes):
    raise ValueError('No weights quantized')
del model.graph.initializer[:]
model.graph.initializer.extend(converted + extra_initializers)
original_nodes = list(model.graph.node)
del model.graph.node[:]
model.graph.node.extend(extra_nodes + original_nodes)
a.output.parent.mkdir(parents=True, exist_ok=True)
onnx.save_model(model, str(a.output))
onnx.checker.check_model(str(a.output))
print('saved', a.output, a.output.stat().st_size, flush=True)
