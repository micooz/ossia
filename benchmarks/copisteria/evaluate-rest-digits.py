"""Evaluate a candidate OpenCV CRNN against controlled LilyPond digit crops."""

import argparse
import json
import subprocess
import tempfile
from pathlib import Path

import numpy as np
import onnxruntime as ort
from PIL import Image, ImageEnhance, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
COUNTS = (2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 16, 24, 32)
CHARSET = "0123456789abcdefghijklmnopqrstuvwxyz"


def read_text(session, image):
    pixels = np.asarray(image.resize((100, 32)), dtype=np.float32)
    tensor = ((pixels - 127.5) / 127.5)[None, None]
    output = session.run(None, {session.get_inputs()[0].name: tensor})[0]
    indices = output.argmax(axis=-1).flatten()
    text, previous = "", -1
    for index in indices:
        if index and index != previous:
            text += CHARSET[index - 1]
        previous = index
    return text


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model", type=Path, help="OpenCV Zoo English CRNN ONNX model")
    parser.add_argument("lilypond", type=Path, help="LilyPond executable")
    args = parser.parse_args()
    session = ort.InferenceSession(str(args.model), providers=["CPUExecutionProvider"])
    fixture = (
        ROOT / "packages/ossia-models/tests/copisteria/fixtures/multimeasure-rest.ly"
    ).read_text()
    results = []
    with tempfile.TemporaryDirectory(prefix="ossia-rest-digits-") as temporary:
        directory = Path(temporary)
        for count in COUNTS:
            source = directory / f"{count}.ly"
            source.write_text(fixture.replace("R1*8", f"R1*{count}"))
            subprocess.run(
                [
                    str(args.lilypond),
                    "-dresolution=170",
                    "--png",
                    "-o",
                    str(directory / str(count)),
                    str(source),
                ],
                check=True,
                capture_output=True,
            )
            image = Image.open(directory / f"{count}.png").convert("L")
            pixels = np.asarray(image)
            # This window is specific to the controlled LilyPond fixture.
            ys, xs = np.where(pixels[70:106, 460:600] < 150)
            if not len(xs):
                raise ValueError(f"missing digit crop for {count}")
            bounds = (
                int(xs.min()) + 458,
                int(ys.min()) + 68,
                int(xs.max()) + 463,
                int(ys.max()) + 73,
            )
            crop = image.crop(bounds)
            lowres = crop.resize(
                (max(3, crop.width // 3), max(3, crop.height // 3))
            ).resize(crop.size)
            variants = {
                "clean": crop,
                "lowres": lowres,
                "blur": crop.filter(ImageFilter.GaussianBlur(1.2)),
                "dim": ImageEnhance.Contrast(crop).enhance(0.35),
            }
            results.append(
                {
                    "count": count,
                    **{
                        name: read_text(session, value)
                        for name, value in variants.items()
                    },
                }
            )
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
