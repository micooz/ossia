#!/usr/bin/env python3
"""Compare ONNX and official MuScriptor on a real five-second PCM segment."""
import argparse
import time
from pathlib import Path
import numpy as np
import onnxruntime as ort
import soundfile as sf
import torch
from scipy.signal import resample_poly
from math import gcd
from safetensors.torch import load_file
import muscriptor.accelerator
from muscriptor.modules.conditioners import WavCondition
from muscriptor.modules.streaming import init_states,increment_steps
from muscriptor.tokenizer.mt3 import MT3Tokenizer, MT3_FULL_PLUS_GROUP_NAMES
from muscriptor.transcription_model import _build_model,_CONFIGS,_remap_single_codebook_keys

p=argparse.ArgumentParser()
p.add_argument('variant',choices=('small','medium'))
p.add_argument('weights',type=Path)
p.add_argument('conditioner',type=Path)
p.add_argument('decoder',type=Path)
p.add_argument('audio',type=Path)
p.add_argument('--steps',type=int,default=4)
p.add_argument('--offset',type=float,default=0)
p.add_argument('--instrument',type=int,default=-1)
p.add_argument('--restrict-instrument', action='store_true')
a=p.parse_args()
torch.set_num_threads(4)
muscriptor.accelerator.synchronize=lambda:None
cfg=_CONFIGS[a.variant]
model=_build_model(torch.device('cpu'),cfg).eval()
model.load_state_dict(_remap_single_codebook_keys(load_file(str(a.weights))),strict=True)
y,sr=sf.read(a.audio,dtype='float32',always_2d=True)
y=y.mean(axis=1)
y=y[int(a.offset*sr):]
g=gcd(sr,16000)
y=resample_poly(y,16000//g,sr//g)[:80000]
y=np.pad(y,(0,max(0,80000-len(y)))).astype(np.float32).reshape(1,80000)
options=ort.SessionOptions()
options.intra_op_num_threads=4
options.inter_op_num_threads=1
conditioner=ort.InferenceSession(str(a.conditioner),sess_options=options,providers=['CPUExecutionProvider'])
decoder=ort.InferenceSession(str(a.decoder),sess_options=options,providers=['CPUExecutionProvider'])
inst=np.array([[a.instrument]],np.int64)
ds=np.array([[-1]],np.int64)
forbidden = []
if a.restrict_instrument:
 names = [name for name, value in MT3_FULL_PLUS_GROUP_NAMES.items() if value == a.instrument]
 if not names:
  raise ValueError('instrument ID has no group name')
 forbidden = MT3Tokenizer(instrument_vocabulary='MT3_FULL_PLUS').forbidden_token_ids(names)

with torch.inference_mode():
 wav=WavCondition(torch.from_numpy(y).unsqueeze(1),torch.tensor([80000]),[16000],[None],[0.0])
 cond=model.condition_provider.conditioners
 wav_emb,_=cond['self_wav'](wav)
 inst_emb,_=cond['instrument_group'](torch.from_numpy(inst) + 1)
 ds_emb,_=cond['dataset_name'](torch.from_numpy(ds) + 1)
 prefix=torch.cat((inst_emb,ds_emb,wav_emb),dim=1)
 prefix_onnx=conditioner.run(None,{'audio':y,'instrument_ids':inst,'dataset_ids':ds})[0]
 print('conditioner max_abs',float(np.max(np.abs(prefix.numpy()-prefix_onnx))),flush=True)
 k=np.zeros((cfg.num_layers,1,cfg.num_heads,0,cfg.dim//cfg.num_heads),np.float32);v=k.copy()
 states=init_states(model,1,503+a.steps+4)
 token=torch.tensor([[cfg.card]],dtype=torch.long)
 token_onnx=np.array([[cfg.card]],dtype=np.int64)
 for step in range(a.steps):
  t=time.perf_counter()
  ref=model(token,{'condition':(prefix,None)} if step==0 else {},first_step=step==0,model_state=states)
  torch_sec=time.perf_counter()-t
  t=time.perf_counter()
  out,k,v=decoder.run(None,{'tokens':token_onnx,'prefix':prefix_onnx if step==0 else prefix_onnx[:,:0], 'past_k':k,'past_v':v})
  ort_sec=time.perf_counter()-t
  ref_choices=ref.numpy()[0,-1,:1393].copy(); out_choices=out[0,-1,:1393].copy()
  ref_choices[forbidden]=-np.inf; out_choices[forbidden]=-np.inf
  rt=int(ref_choices.argmax()); ot=int(out_choices.argmax())
  print('step',step,'max_abs',float(np.max(np.abs(ref.numpy()-out))),'torch_token',rt,'onnx_token',ot,'torch_sec',torch_sec,'onnx_sec',ort_sec,flush=True)
  if rt == 1 or ot == 1:
   print('end_of_sequence', 'both' if rt == ot else 'mismatch', flush=True)
   break
  increment_steps(model,states,token.shape[1]+(prefix.shape[1] if step==0 else 0))
  token=torch.tensor([[rt]],dtype=torch.long)
  token_onnx=np.array([[ot]],dtype=np.int64)
