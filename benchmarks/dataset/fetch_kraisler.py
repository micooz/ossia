"""Fetch and verify pinned dataset ZIP members using HTTP byte ranges."""

import argparse
import io
import json
import os
from pathlib import Path
import tempfile
import urllib.request
import zipfile

from catalog import ROOT, target_path, valid


class RangeReader(io.RawIOBase):
    def __init__(self, url, size):
        self.url, self.size, self.position = url, size, 0

    def readable(self):
        return True

    def seekable(self):
        return True

    def tell(self):
        return self.position

    def seek(self, offset, whence=0):
        position = offset if whence == 0 else self.position + offset if whence == 1 else self.size + offset
        if position < 0:
            raise ValueError("negative seek")
        self.position = position
        return position

    def read(self, size=-1):
        if size < 0:
            size = self.size - self.position
        if not size or self.position >= self.size:
            return b""
        end = min(self.size - 1, self.position + size - 1)
        request = urllib.request.Request(self.url, headers={"Range": f"bytes={self.position}-{end}"})
        with urllib.request.urlopen(request, timeout=120) as response:
            if response.status != 206 or response.headers.get("Content-Range") != f"bytes {self.position}-{end}/{self.size}":
                raise ValueError("server returned an unexpected archive range")
            data = response.read()
        if len(data) != end - self.position + 1:
            raise ValueError("short archive range")
        self.position += len(data)
        return data


def run(data_dir, verify_only=False, group="kraisler"):
    metadata = json.loads((ROOT / f"metadata/{group}/catalog.json").read_text())
    entries = metadata["files"]
    missing = []
    for entry in entries:
        target = target_path(data_dir, entry)
        if target.exists() and not valid(target, entry):
            raise ValueError(f"existing file has unexpected content: {target}")
        if not target.exists():
            missing.append(entry)
    if verify_only:
        if missing:
            raise ValueError(f"{len(missing)} {group} files missing")
    elif missing:
        source = metadata["archive"]
        with zipfile.ZipFile(RangeReader(source["url"], source["bytes"])) as archive:
            for entry in missing:
                info = archive.getinfo(entry["member"])
                if info.file_size != entry["bytes"]:
                    raise ValueError(f"archive member size mismatch: {entry['member']}")
                target = target_path(data_dir, entry)
                target.parent.mkdir(parents=True, exist_ok=True)
                temporary = None
                try:
                    with tempfile.NamedTemporaryFile(dir=target.parent, delete=False) as output:
                        temporary = Path(output.name)
                        with archive.open(info) as source_file:
                            while chunk := source_file.read(1024 * 1024):
                                output.write(chunk)
                    if not valid(temporary, entry):
                        raise ValueError(f"archive member hash mismatch: {entry['member']}")
                    # Do not replace a file another process installed while downloading.
                    try:
                        os.link(temporary, target)
                    except FileExistsError:
                        if not valid(target, entry):
                            raise ValueError(f"unexpected file appeared: {target}")
                finally:
                    if temporary:
                        temporary.unlink(missing_ok=True)
    print(f"Verified {len(entries)} {group} files")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data-dir", type=Path, default=ROOT / "data")
    parser.add_argument("--verify", action="store_true")
    parser.add_argument("--group", choices=("kraisler", "groove"), default="kraisler")
    args = parser.parse_args()
    run(args.data_dir, args.verify, args.group)


if __name__ == "__main__":
    main()
