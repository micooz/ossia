#!/usr/bin/env python3
"""Export an explicit-cache MuScriptor decoder from official checkpoints.

Requires the upstream MuScriptor v0.4.0 source on PYTHONPATH. Input cache has
shape [layers,batch,heads,past,head_dim]; prefix may have length zero.
"""
import argparse
from pathlib import Path

import torch
from torch import nn
from torch.nn import functional as F
from safetensors.torch import load_file
from muscriptor.modules.streaming import init_states, increment_steps
from muscriptor.modules.transformer import create_sin_embedding
from muscriptor.transcription_model import _build_model, _CONFIGS, _remap_single_codebook_keys


class Decoder(nn.Module):
    def __init__(self, model):
        super().__init__()
        self.model = model

    def forward(self, tokens, prefix, past_k, past_v):
        model = self.model
        batch, count = tokens.shape
        x = torch.cat((prefix, model.emb(tokens)), dim=1)
        length = x.shape[1]
        past_len = past_k.shape[3]
        positions = torch.arange(length, device=x.device).view(1, -1, 1) + past_len
        x = x + create_sin_embedding(positions, model.dim, model.transformer.max_period)
        new_k, new_v = [], []
        for i, layer in enumerate(model.transformer.layers):
            attn = layer.self_attn
            qkv = F.linear(layer.norm1(x), attn.in_proj_weight)
            qkv = qkv.reshape(batch, length, 3, attn.num_heads, attn.dim_per_head)
            q, k, v = qkv.unbind(dim=2)
            q, k, v = q.transpose(1, 2), k.transpose(1, 2), v.transpose(1, 2)
            k = torch.cat((past_k[i], k), dim=2)
            v = torch.cat((past_v[i], v), dim=2)
            new_k.append(k)
            new_v.append(v)
            scores = torch.matmul(q, k.transpose(-1, -2)) * (attn.dim_per_head ** -0.5)
            qpos = torch.arange(length, device=x.device) + past_len
            kpos = torch.arange(k.shape[2], device=x.device)
            scores = scores.masked_fill(kpos.view(1, 1, 1, -1) > qpos.view(1, 1, -1, 1), float('-inf'))
            result = torch.matmul(torch.softmax(scores, dim=-1), v)
            result = result.transpose(1, 2).reshape(batch, length, model.dim)
            x = x + attn.out_proj(result)
            x = x + layer.linear2(F.gelu(layer.linear1(layer.norm2(x))))
        logits = model.linear(model.out_norm(x[:, -count:, :]))
        return logits, torch.stack(new_k), torch.stack(new_v)


def main():
    p = argparse.ArgumentParser()
    p.add_argument('variant', choices=('small', 'medium'))
    p.add_argument('weights', type=Path)
    p.add_argument('output', type=Path)
    p.add_argument('--export', action='store_true')
    args = p.parse_args()
    torch.set_num_threads(4)
    torch.manual_seed(20261207)
    cfg = _CONFIGS[args.variant]
    model = _build_model(torch.device('cpu'), cfg).eval()
    state = _remap_single_codebook_keys(load_file(str(args.weights)))
    model.load_state_dict(state, strict=True)
    del state
    wrapper = Decoder(model).eval()
    tokens = torch.tensor([[cfg.card]], dtype=torch.int64)
    prefix = torch.randn(1, 3, cfg.dim)
    empty = torch.zeros(cfg.num_layers, 1, cfg.num_heads, 0, cfg.dim // cfg.num_heads)
    with torch.inference_mode():
        states = init_states(model, 1, 32)
        reference = model(tokens, {'condition': (prefix, None)}, first_step=True, model_state=states)
        actual, k, v = wrapper(tokens, prefix, empty, empty)
        diff = (reference - actual).abs().max().item()
        print('prefill max_abs', diff, flush=True)
        if diff > 1e-4:
            raise ValueError('prefill mismatch')
        increment_steps(model, states, prefix.shape[1] + tokens.shape[1])
        token2 = torch.tensor([[0]], dtype=torch.int64)
        reference2 = model(token2, {}, first_step=False, model_state=states)
        actual2, _, _ = wrapper(token2, prefix[:, :0], k, v)
        diff2 = (reference2 - actual2).abs().max().item()
        print('cached decode max_abs', diff2, flush=True)
        if diff2 > 1e-4:
            raise ValueError('decode mismatch')
        if args.export:
            args.output.parent.mkdir(parents=True, exist_ok=True)
            dynamic = {'tokens': {0:'batch',1:'tokens'}, 'prefix': {0:'batch',1:'prefix'},
                       'past_k': {1:'batch',3:'past'}, 'past_v': {1:'batch',3:'past'},
                       'logits': {0:'batch',1:'tokens'},
                       'present_k': {1:'batch',3:'total'}, 'present_v': {1:'batch',3:'total'}}
            torch.onnx.export(wrapper, (tokens, prefix, k, v), str(args.output),
                              input_names=['tokens','prefix','past_k','past_v'],
                              output_names=['logits','present_k','present_v'],
                              dynamic_axes=dynamic, opset_version=17, dynamo=False)
            print('exported', args.output, flush=True)


if __name__ == '__main__':
    main()
