#!/usr/bin/env python3
"""Store constant MatMul weights in FP16 while retaining FP32 graph I/O/compute."""
import argparse
from pathlib import Path
import numpy as np
import onnx
from onnx import helper, numpy_helper, TensorProto
p=argparse.ArgumentParser()
p.add_argument('input',type=Path)
p.add_argument('output',type=Path)
a=p.parse_args()
model=onnx.load(str(a.input))
weights={n.input[1] for n in model.graph.node if n.op_type=='MatMul' and len(n.input)==2}
initializers=[]
casts=[]
for tensor in model.graph.initializer:
    if tensor.name in weights and tensor.data_type == TensorProto.FLOAT and len(tensor.dims)==2:
        name=tensor.name+'.fp16'
        initializers.append(numpy_helper.from_array(numpy_helper.to_array(tensor).astype(np.float16),name))
        casts.append(helper.make_node('Cast',[name],[tensor.name],name=tensor.name+'.restore',to=TensorProto.FLOAT))
    else:
        initializers.append(tensor)
if not casts:
    raise ValueError('No weights converted')
del model.graph.initializer[:]
model.graph.initializer.extend(initializers)
nodes=list(model.graph.node)
del model.graph.node[:]
model.graph.node.extend(casts+nodes)
onnx.save_model(model,str(a.output))
onnx.checker.check_model(str(a.output))
print('FP16 weights:',len(casts),'saved',a.output,a.output.stat().st_size,flush=True)
