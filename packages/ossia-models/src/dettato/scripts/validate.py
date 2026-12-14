"""Compare the exported graphs with the unmodified KobiMusic CPU models."""

import json
import numpy as np
import onnx
import onnxruntime as ort
import soxr
import torch
import export


def session(folder, name):
    path = folder / (name + ".onnx")
    onnx.checker.check_model(str(path))
    opt = ort.SessionOptions()
    opt.intra_op_num_threads = 4
    opt.enable_mem_pattern = False
    return ort.InferenceSession(str(path), opt, providers=["CPUExecutionProvider"])


def compare(name, actual, expected, limit):
    if isinstance(expected, torch.Tensor):
        expected = expected.numpy()
    delta = np.max(np.abs(actual - expected))
    print(name, actual.shape, float(delta))
    if actual.shape != np.shape(expected) or not np.isfinite(delta) or delta > limit:
        raise ValueError(f"{name} max absolute error exceeds {limit}")


def transcription(folder):
    model, _ = export.load_transcriber()
    x = torch.randn(1, 128000) * 0.05
    expected = export.TranscriberGraph(model)(x)
    got = session(folder, "transcriber-taps").run(None, {"audio": x.numpy()})
    for key, a, b, t in zip(
        ["maps", "hidden", "stem"], got, expected, [1e-4, 0.01, 0.01]
    ):
        compare(key, a, b, t)


def evidence(folder):
    from dettato import hub
    from dettato.evidence.model import Repairer, context_features, grid_features

    r = Repairer(**hub.load_config("evidence")["model"]).eval()
    r.load_state_dict(hub.load_state("evidence"))
    sess = session(folder, "evidence")
    for n in [1, 7, 60, 500]:
        b = dict(
            inst=torch.zeros(1, n, dtype=torch.long),
            pitch=torch.randint(21, 109, (1, n)),
            vel=torch.randint(1, 128, (1, n)),
            on=torch.sort(torch.rand(1, n) * 8)[0],
            dur=torch.rand(1, n) + 0.02,
            ev=torch.randn(1, n, 769),
            mask=torch.ones(1, n, dtype=torch.bool),
        )
        b.update(ctx=context_features(b), grid=grid_features(b))
        want = r(b)
        out = sess.run(None, {i.name: b[i.name].numpy() for i in sess.get_inputs()})
        for name, a in zip(["keep", "don", "dur", "ins"], out):
            compare(name, a, want[name], 1e-4)


def grouping(folder):
    model, _ = export.load_grouper()
    sess = session(folder, "grouper")
    a = torch.randn(1, 408000) * 0.1
    x = torch.zeros(1, 768, 12)
    x[:, :, 2] = 60
    mask = torch.zeros(1, 768)
    n = 128
    mask[:, :n] = 1
    x[0, :n, 0] = torch.sort(torch.rand(n) * 23)[0]
    x[0, :n, 1] = x[0, :n, 0] + 0.25
    x[0, :n, 2] = torch.randint(21, 109, (n,)).float()
    x[0, :n, 4:] = torch.rand(n, 8)
    f = torch.randn(1, 768, 3, 368)
    want = export.GrouperGraph(model)(a, x, mask, f)
    out = sess.run(
        None, dict(audio=a.numpy(), notes=x.numpy(), mask=mask.numpy(), feat=f.numpy())
    )
    for key, u, v in zip(["inst", "emb", "h"], out, want):
        compare(key, u[:, :n], v[:, :n], 0.5)
    agreement = (out[0][0, :n].argmax(-1) == want[0][0, :n].argmax(-1).numpy()).mean()
    print("grouper agreement", agreement)
    if agreement < 0.98:
        raise ValueError("Grouper class disagreement")
    head = json.loads((folder / "grouper-head.json").read_text())
    for l, layer in zip(
        head["th"], [m for m in model.heads.th if hasattr(m, "weight")], strict=True
    ):
        compare(
            "weight", np.array(l["w"]).reshape(l["out"], l["in"]), layer.weight, 1e-7
        )
        compare("bias", np.array(l["b"]), layer.bias, 1e-7)


def percussion(folder):
    from dettato.drums.features import features, level_gain

    d = export.load_drums()
    sess = session(folder, "drums")
    for seconds in [1, 9]:
        x = (torch.randn(44100 * seconds) * 0.08).numpy()
        audio = x * level_gain(x)
        low = soxr.resample(audio, 44100, 16000, quality="HQ")
        expected = d.probabilities(features(x).astype(np.float32))
        data = dict(
            audio44=audio[None],
            audio16=low[None],
            frames=np.array(len(low) // 160, dtype=np.int64),
        )
        for output, a in zip(sess.get_outputs(), sess.run(None, data)):
            compare(
                output.name, a if a.ndim == 0 else a[0], expected[output.name], 0.01
            )


if __name__ == "__main__":
    path = export.configure(__doc__)
    with torch.no_grad():
        for stage in (transcription, evidence, grouping, percussion):
            stage(path)
