#!/usr/bin/env python3
"""Export a shared raw-PCM MuScriptor conditioner with upstream stored buffers."""
import argparse
from pathlib import Path
import torch
import numpy as np
import onnxruntime as ort
from torch import nn
from torch.nn import functional as F
from safetensors.torch import load_file
import muscriptor.accelerator
from muscriptor.modules.conditioners import WavCondition
from muscriptor.transcription_model import _build_model, _CONFIGS, _remap_single_codebook_keys

class Conditioner(nn.Module):
    def __init__(self, model):
        super().__init__()
        self.mel = model.condition_provider.conditioners['self_wav']
        self.instruments = model.condition_provider.conditioners['instrument_group']
        self.dataset = model.condition_provider.conditioners['dataset_name']

    def forward(self, audio, instrument_ids, dataset_ids):
        transform = self.mel.mel_spec_transform
        padded = F.pad(audio.unsqueeze(1), (1024, 1024), mode='reflect').squeeze(1)
        spec = torch.stft(padded, n_fft=2048, hop_length=160, win_length=2048,
                          window=transform.spectrogram.window, center=False,
                          normalized=False, onesided=True, return_complex=False)
        magnitude = torch.sqrt((spec * spec).sum(dim=-1)).transpose(1, 2)
        log_mel = torch.log(torch.matmul(magnitude, transform.mel_scale.fb) + self.mel.eps)
        audio_emb = self.mel.output_proj(log_mel)
        mask = torch.arange(audio_emb.shape[1], device=audio.device) < (audio.shape[1] / 160)
        audio_emb = audio_emb * mask.view(1, -1, 1)
        inst = self.instruments.embed(instrument_ids + 2)
        data = self.dataset.embed(dataset_ids + 2)
        return torch.cat((inst, data, audio_emb), dim=1)

p=argparse.ArgumentParser()
p.add_argument('variant', choices=('small','medium'))
p.add_argument('weights', type=Path)
p.add_argument('output', type=Path)
a=p.parse_args()
torch.set_num_threads(4)
# This export runs exclusively on CPU; avoid synchronizing a separate accelerator.
muscriptor.accelerator.synchronize = lambda: None
torch.manual_seed(20261207)
model=_build_model(torch.device('cpu'), _CONFIGS[a.variant]).eval()
model.load_state_dict(_remap_single_codebook_keys(load_file(str(a.weights))), strict=True)
wrapper=Conditioner(model).eval()
audio=torch.rand(1,80000)*2-1
instrument=torch.tensor([[0]],dtype=torch.int64)
dataset=torch.tensor([[-1]],dtype=torch.int64)
with torch.inference_mode():
    wav=WavCondition(audio.unsqueeze(1),torch.tensor([80000]),[16000],[None],[0.0])
    wav_emb,_=wrapper.mel(wav)
    inst_emb,_=wrapper.instruments(instrument + 1)
    dataset_emb,_=wrapper.dataset(dataset + 1)
    expected=torch.cat((inst_emb,dataset_emb,wav_emb),dim=1)
    actual=wrapper(audio,instrument,dataset)
    print('pytorch max_abs',float((expected-actual).abs().max()),'shape',tuple(actual.shape),flush=True)
    if float((expected-actual).abs().max()) > 1e-4:
        raise ValueError('conditioner mismatch')
    torch.onnx.export(wrapper,(audio,instrument,dataset),str(a.output),input_names=['audio','instrument_ids','dataset_ids'],
        output_names=['prefix'],dynamic_axes={'instrument_ids':{1:'instrument_count'},'prefix':{1:'prefix'}},
        opset_version=17,dynamo=False)
    print('exported',a.output,flush=True)

options=ort.SessionOptions()
options.intra_op_num_threads=4
session=ort.InferenceSession(str(a.output), sess_options=options, providers=['CPUExecutionProvider'])
for label, case in [('noise',audio),('silence',torch.zeros_like(audio)),('quiet',audio*1e-5)]:
    with torch.inference_mode():
        wav=WavCondition(case.unsqueeze(1),torch.tensor([80000]),[16000],[None],[0.0])
        wav_emb,_=wrapper.mel(wav)
        reference=torch.cat((inst_emb,dataset_emb,wav_emb),dim=1).numpy()
    value=session.run(None,{'audio':case.numpy(),'instrument_ids':instrument.numpy(),'dataset_ids':dataset.numpy()})[0]
    error=float(np.max(np.abs(reference-value)))
    print(label,'onnx max_abs',error,flush=True)
    if not np.isfinite(value).all() or error > 1e-3:
        raise ValueError('ONNX conditioner mismatch')
