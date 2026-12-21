"""Fetch and verify the official Spotify Basic Pitch ONNX model (`nmp.onnx`)."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import urllib.request
import onnx

SCRIPTS_DIR = Path(__file__).resolve().parent
PINS = json.loads((SCRIPTS_DIR / "checkpoints.json").read_text())


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def fetch_model(output_dir: Path, local_source: Path | None = None) -> Path:
    output_dir.mkdir(parents=True, exist_ok=True)
    info = PINS["model"]
    dst = output_dir / info["file"]
    if local_source is not None:
        src = local_source / info["upstream_path"] if local_source.is_dir() else local_source
        shutil.copyfile(src, dst)
    elif not dst.exists():
        print(f"Downloading {info['url']}")
        tmp = dst.with_suffix(".part")
        urllib.request.urlretrieve(info["url"], tmp)
        tmp.replace(dst)

    size = dst.stat().st_size
    sha = sha256_file(dst)
    if size != info["size_bytes"]:
        raise ValueError(f"Size mismatch for {dst.name}: expected {info['size_bytes']}, got {size}")
    if sha != info["sha256"]:
        raise ValueError(f"SHA-256 mismatch for {dst.name}: expected {info['sha256']}, got {sha}")
    onnx.checker.check_model(str(dst))
    print(f"Verified {dst} ({size} bytes, sha256={sha})")
    return dst


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--source", type=Path, default=None, help="Optional local spotify/basic-pitch checkout or nmp.onnx")
    args = parser.parse_args()
    fetch_model(args.output, args.source)


if __name__ == "__main__":
    main()
