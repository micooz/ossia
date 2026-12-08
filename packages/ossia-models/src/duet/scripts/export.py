import argparse
from pathlib import Path
import torch
from duet.pipeline import DuET
from duet.midi import read_performance_midi
from duet.features import build_window
from duet.layers import apply_rotary
from torch.nn import functional as F

parser = argparse.ArgumentParser(description='Export the DuET encoder and decoder to ONNX.')
parser.add_argument('--model', type=Path, required=True, help='Official DuET model bundle')
parser.add_argument('--midi', type=Path, required=True, help='Performance MIDI for tracing')
parser.add_argument('--output', type=Path, required=True, help='New ONNX output directory')
args = parser.parse_args()
root = args.output
root.mkdir(parents=True, exist_ok=True)
torch.set_num_threads(4)
model = DuET.from_pretrained(args.model, device='cpu').model
data = read_performance_midi(args.midi)
batch, _, _ = build_window(data, 0.)
keys = ['roll','frame_times_rel','frame_valid','frame_is_context','note_pitch','note_onset_rel','note_duration_sec','note_velocity','note_masked','note_mask','note_is_context']

class Encoder(torch.nn.Module):
    def __init__(self, m): super().__init__(); self.m = m
    def forward(self, *args):
        b = dict(zip(keys,args)); memory, valid, _ = self.m.encode(b)
        return memory['note'], memory['frame'], valid['note'], valid['frame']

class Decoder(torch.nn.Module):
    def __init__(self, m): super().__init__(); self.m = m
    def forward(self, ids, known, context, pitch, position, note_memory, frame_memory, note_valid, frame_valid, note_query, note_keys, frame_query, frame_keys, *kv):
        m = self.m
        x = m.embed(ids, known, context, first=False)
        # BOS replaces the token embedding, before adding context and pitch.
        bos = m.bos_embedding[None,None,:] + m.decoder_region_embedding(context.long())
        x = torch.where(position.reshape(1,1,1)==0, bos, x) + m.current_pitch_embedding(pitch.long())
        outputs = []
        for j, block in enumerate(m.blocks):
            a = block.self_attention; q = block.norms[0](x)
            cos, sin = m.rotary(position.reshape(1,1).float())
            query = apply_rotary(a._split(a.q_proj(q)), cos, sin)
            key = apply_rotary(a._split(a.k_proj(q)), cos, sin)
            value = a._split(a.v_proj(q))
            key = torch.cat((kv[2*j], key), 2); value = torch.cat((kv[2*j+1], value), 2)
            outputs.extend((key,value))
            y = F.scaled_dot_product_attention(query,key,value,dropout_p=0.0)
            x = x + a.o_proj(y.transpose(1,2).reshape_as(x))
            if j % 2 == 0:
                memory, valid, rotary, qpos, kpos = note_memory,note_valid,m.note_rotary,note_query,note_keys
            else:
                memory, valid, rotary, qpos, kpos = frame_memory,frame_valid,m.rotary,frame_query,frame_keys
            x = x + block.cross(block.norms[1](x), memory, valid, rotary, qpos, key_positions=kpos)
            x = x + block.ffn(block.norms[2](x))
        x = m.final_norm(x)
        return tuple(head(x) for head in m.heads) + tuple(outputs)

enc = Encoder(model).eval(); dec = Decoder(model).eval()
dynamic = {k:{2:'frames'} if k=='roll' else {1:'frames'} if k.startswith('frame_') else {1:'notes'} for k in keys}
dynamic.update({'note_memory':{1:'notes_plus_one'},'frame_memory':{1:'frames_plus_one'},'note_valid_out':{1:'notes_plus_one'},'frame_valid_out':{1:'frames_plus_one'}})
args=tuple(batch[k] for k in keys)
with torch.no_grad():
    torch.onnx.export(enc,args,str(root/'encoder.onnx'),input_names=keys,output_names=['note_memory','frame_memory','note_valid_out','frame_valid_out'],dynamic_axes=dynamic,opset_version=17,dynamo=False)
    memories = enc(*args)
    positions = model.positions(batch, {'note':memories[0],'frame':memories[1]})
    nq,nk = positions['note']; fq,fk = positions['frame']
    names=['ids','known','context','pitch','position','note_memory','frame_memory','note_valid','frame_valid','note_query','note_keys','frame_query','frame_keys'] + [f'kv{i}' for i in range(16)]
    cache=[torch.zeros(1,8,1,64) for _ in range(16)]
    inp=(torch.zeros(1,1,model.codec.width,dtype=torch.long),torch.zeros(1,1,model.codec.width,dtype=torch.bool),torch.zeros(1,1,dtype=torch.bool),batch['note_pitch'][:,:1],torch.tensor(1),*memories,nq[:,:1],nk,fq[:,:1],fk,*cache)
    outnames=[f'logit{i}' for i in range(model.codec.width)]+[f'newkv{i}' for i in range(16)]
    dyn={'note_memory':{1:'notes'},'note_valid':{1:'notes'},'note_keys':{1:'notes'},'frame_memory':{1:'frames'},'frame_valid':{1:'frames'},'frame_keys':{1:'frames'}}
    dyn.update({f'kv{i}':{2:'history'} for i in range(16)})
    dyn.update({f'newkv{i}':{2:'new_history'} for i in range(16)})
    torch.onnx.export(dec,inp,str(root/'decoder.onnx'),input_names=names,output_names=outnames,dynamic_axes=dyn,opset_version=17,dynamo=False)
print('export complete')
