"""Extract only the expected installer pairs from one verified controller run."""

import hashlib
import json
import os
from pathlib import Path
import re
import zipfile

ARCHES = {"arm64": "aarch64", "x86_64": "x86_64"}


def accept(archive, destination, env, lock):
    expected = {
        "sha": env["GITHUB_SHA"],
        "tag": env["GITHUB_REF_NAME"],
        "binding": env["BINDING"],
        "docs": env["DOCS_HASH"],
        "engines": [lock["targets"]["darwin-" + arch]["engineBuildId"] for arch in ARCHES],
    }
    if not re.fullmatch(r"v\d+\.\d+\.\d+(-beta\.\d+)?", expected["tag"]):
        raise ValueError("Invalid version")
    accepted = []
    with zipfile.ZipFile(archive) as bundle:
        names = bundle.namelist()
        if len(names) != len(set(names)) or len(names) > 7:
            raise ValueError("Unexpected candidate set")
        if bundle.getinfo("request.json").file_size > 4096 or json.loads(bundle.read("request.json")) != expected:
            raise ValueError("Candidate metadata mismatch")
        for arch, cpu in ARCHES.items():
            prefix = arch + "/"
            if not any(name.startswith(prefix) for name in names):
                continue
            stem = f"ossia_{expected['tag'][1:]}_{cpu}-apple-darwin"
            files = [stem + ".app.zip", stem + ".dmg"]
            try:
                sums = prefix + "SHA256SUMS"
                if bundle.getinfo(sums).file_size > 1024:
                    raise ValueError("Oversize checksum file")
                checksums = bundle.read(sums).decode().splitlines()
                actual = []
                for name in files:
                    info = bundle.getinfo(prefix + name)
                    if not 0 < info.file_size <= 512 * 1024 * 1024:
                        raise ValueError("Invalid installer size")
                    digest = hashlib.sha256()
                    folder = destination / arch
                    folder.mkdir(exist_ok=True, parents=True)
                    with bundle.open(info) as src, (folder / name).open("xb") as out:
                        while data := src.read(1024 * 1024):
                            digest.update(data)
                            out.write(data)
                    actual.append(f"{digest.hexdigest()}  {name}")
                if checksums != actual:
                    raise ValueError("Checksum mismatch")
                accepted.append(arch)
            except (KeyError, ValueError, zipfile.BadZipFile):
                print(f"::warning::Rejected {arch} candidate")
    return accepted


if __name__ == "__main__":
    root = Path(os.environ["RUNNER_TEMP"])
    engines = json.loads(Path("vendor/ENGINE.lock").read_text())
    accepted = accept(root / "candidates.zip", root / "verified", os.environ, engines)
    with open(os.environ["GITHUB_OUTPUT"], "a") as outputs:
        for arch in accepted:
            print(f"{arch}=true", file=outputs)
