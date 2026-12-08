"""Export cross-attention projections once per window and a cached decode step."""
import runpy
from pathlib import Path
import torch
from torch.nn import functional as F
from duet.layers import apply_rotary

s = runpy.run_path(str(Path(__file__).with_name('export.py')))
root, model, batch, memories = (s[k] for k in ('root', 'model', 'batch', 'memories'))
nq, nk = s['nq'], s['nk']
fq, fk = s['fq'], s['fk']


class CrossCache(torch.nn.Module):
    def __init__(self, m):
        super().__init__()
        self.m = m

    def forward(self, note_memory, frame_memory, note_keys, frame_keys):
        result = []
        for i, block in enumerate(self.m.blocks):
            memory, pos = (note_memory, note_keys) if i % 2 == 0 else (frame_memory, frame_keys)
            rotary = self.m.note_rotary if i % 2 == 0 else self.m.rotary
            weights = block.cross_attention.in_proj_weight.chunk(3)
            biases = block.cross_attention.in_proj_bias.chunk(3)
            split = block.self_attention._split
            key = rotary.rotate(split(F.linear(memory, weights[1], biases[1])), pos)
            value = split(F.linear(memory, weights[2], biases[2]))
            result.extend((key, value))
        return tuple(result)


class CachedDecoder(torch.nn.Module):
    def __init__(self, m):
        super().__init__()
        self.m = m

    def forward(self, ids, known, context, pitch, position, note_valid, frame_valid, note_query, frame_query, *caches):
        m = self.m
        x = m.embed(ids, known, context, first=False)
        bos = m.bos_embedding[None, None, :] + m.decoder_region_embedding(context.long())
        x = torch.where(position.reshape(1, 1, 1) == 0, bos, x) + m.current_pitch_embedding(pitch.long())
        result = []
        for i, block in enumerate(m.blocks):
            a = block.self_attention
            q = block.norms[0](x)
            cos, sin = m.rotary(position.reshape(1, 1).float())
            query = apply_rotary(a._split(a.q_proj(q)), cos, sin)
            key = apply_rotary(a._split(a.k_proj(q)), cos, sin)
            value = a._split(a.v_proj(q))
            key = torch.cat((caches[2*i], key), 2)
            value = torch.cat((caches[2*i+1], value), 2)
            result.extend((key, value))
            y = F.scaled_dot_product_attention(query, key, value, dropout_p=0.0)
            x = x + a.o_proj(y.transpose(1, 2).reshape_as(x))
            valid, rotary, pos = (note_valid, m.note_rotary, note_query) if i % 2 == 0 else (frame_valid, m.rotary, frame_query)
            cross = block.cross_attention
            w = cross.in_proj_weight.chunk(3)[0]
            b = cross.in_proj_bias.chunk(3)[0]
            query = rotary.rotate(a._split(F.linear(block.norms[1](x), w, b)), pos)
            key, value = caches[16+2*i:18+2*i]
            y = F.scaled_dot_product_attention(query, key, value, attn_mask=valid[:,None,None,:], dropout_p=0.0)
            x = x + cross.out_proj(y.transpose(1,2).reshape_as(x))
            x = x + block.ffn(block.norms[2](x))
        x = m.final_norm(x)
        return tuple(head(x) for head in m.heads) + tuple(result)


cache_model = CrossCache(model).eval()
decoder = CachedDecoder(model).eval()
cross_names = [f'cross{i}' for i in range(16)]
with torch.no_grad():
    cross_inputs = (memories[0], memories[1], nk, fk)
    cross = cache_model(*cross_inputs)
    dynamic = {'note_memory': {1:'notes'}, 'note_keys': {1:'notes'}, 'frame_memory': {1:'frames'}, 'frame_keys': {1:'frames'}}
    dynamic.update({name:{2:'notes' if (i//2)%2 == 0 else 'frames'} for i,name in enumerate(cross_names)})
    torch.onnx.export(cache_model,cross_inputs,str(root/'cross-cache.onnx'),input_names=['note_memory','frame_memory','note_keys','frame_keys'],output_names=cross_names,dynamic_axes=dynamic,opset_version=17,dynamo=False)
    first=(torch.zeros(1,1,model.codec.width,dtype=torch.long),torch.zeros(1,1,model.codec.width,dtype=torch.bool),torch.zeros(1,1,dtype=torch.bool),batch['note_pitch'][:,:1],torch.tensor(1),memories[2],memories[3],nq[:,:1],fq[:,:1])
    self_cache=tuple(torch.zeros(1,8,1,64) for _ in range(16))
    names=['ids','known','context','pitch','position','note_valid','frame_valid','note_query','frame_query']+[f'kv{i}' for i in range(16)]+cross_names
    outputs=[f'logit{i}' for i in range(model.codec.width)]+[f'newkv{i}' for i in range(16)]
    dyn={'note_valid':{1:'notes'},'frame_valid':{1:'frames'}}
    dyn.update({f'kv{i}':{2:'history'} for i in range(16)})
    dyn.update({f'newkv{i}':{2:'new_history'} for i in range(16)})
    dyn.update({name:{2:'notes' if (i//2)%2 == 0 else 'frames'} for i,name in enumerate(cross_names)})
    torch.onnx.export(decoder,first+self_cache+cross,str(root/'decoder-cached.onnx'),input_names=names,output_names=outputs,dynamic_axes=dyn,opset_version=17,dynamo=False)
print('cached export complete')
