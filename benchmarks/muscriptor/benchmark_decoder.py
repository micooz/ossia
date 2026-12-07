#!/usr/bin/env python3
"""Smoke benchmark for load time, peak RSS and repeated CPU decoder steps."""
import argparse
import json
import platform
import resource
import statistics
import time
import numpy as np
import onnxruntime as ort
p=argparse.ArgumentParser()
p.add_argument('model')
p.add_argument('--medium',action='store_true')
p.add_argument('--steps',type=int,default=20)
a=p.parse_args()
layers,heads,dim=(24,16,1024) if a.medium else (14,12,768)
o=ort.SessionOptions();o.intra_op_num_threads=4;o.inter_op_num_threads=1
start=time.perf_counter();s=ort.InferenceSession(a.model,sess_options=o,providers=['CPUExecutionProvider']); load=time.perf_counter()-start
rng=np.random.default_rng(7)
prefix=rng.normal(0,1,(1,503,dim)).astype(np.float32)
k=np.zeros((layers,1,heads,0,64),np.float32);v=k.copy(); token=np.array([[1395 if a.medium else 1393]],np.int64)
steps=[]
for i in range(a.steps+1):
 start=time.perf_counter(); logits,k,v=s.run(None,{'tokens':token,'prefix':prefix if i==0 else prefix[:,:0], 'past_k':k,'past_v':v});t=time.perf_counter()-start
 if i==0: prefill=t
 else:steps.append(t)
 token=np.array([[int(logits[0,-1,:1393].argmax())]],np.int64)
print(json.dumps({'platform':platform.platform(),'onnxruntime':ort.__version__,'threads':4,'load_seconds':load,'prefill_seconds':prefill,'decode_median_seconds':statistics.median(steps),'peak_rss_bytes':resource.getrusage(resource.RUSAGE_SELF).ru_maxrss},indent=2))
