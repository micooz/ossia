#!/usr/bin/env python3
"""Compare Copisteria's normal and experimental first detector passes."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time
import xml.etree.ElementTree as ET

MODELS = {
    "copista-28m-trunk.onnx": "28a60e3d85b15679ebc2cbd854db289a5525887ad2e843ed52f1cd624f238f92",
    "copista-28m-verifier.onnx": "ead2cc870293504ebd2a3de9ba64b598b285306cae6fae84163c60a71d4d6ba5",
    "copista-evidence.onnx": "37257aacbfab45243fe47fd24d22cee4d0e24e69c78e06e2736fb9e55fcac847",
    "copista-meta.json": "4a378ecf378b3a90f4885b56af6c661c87cada5b5384ab65dacd74ff308de3e4",
}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(binary, models, page, directory, edge, timeout):
    output = directory / f"{edge}.musicxml"
    env = os.environ.copy()
    env["COPISTERIA_PROFILE_FIRST_EDGE"] = str(edge)
    env.pop("COPISTERIA_PROFILE_THREADS", None)
    start = time.monotonic()
    try:
        process = subprocess.run(
            [binary, models, str(output), str(page)],
            env=env,
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
    except subprocess.TimeoutExpired as error:
        return {"status": "timeout", "elapsed_ms": round((time.monotonic() - start) * 1000), "error": str(error)}
    (directory / f"{edge}.log").write_text(process.stderr)
    metrics = {}
    for line in process.stderr.splitlines():
        parts = line.split("\t")
        if len(parts) == 3 and parts[0] == "copisteria-profile":
            metrics.setdefault(parts[1], []).append(float(parts[2]))
    result = {
        "status": "ok" if process.returncode == 0 and output.is_file() else "failed",
        "exit_code": process.returncode,
        "elapsed_ms": round((time.monotonic() - start) * 1000),
        "second_long_edge": int(metrics["second-long-edge"][0]) if "second-long-edge" in metrics else None,
        "timings_ms": {key: value for key, value in metrics.items() if key != "second-long-edge"},
    }
    if result["status"] == "ok":
        xml = ET.parse(output)
        result.update({"xml_sha256": digest(output), "notes": len(xml.findall(".//note")), "measures": len(xml.findall(".//measure"))})
    else:
        result["error"] = "\n".join(line for line in process.stderr.splitlines() if not line.startswith("copisteria-profile\t"))[-2000:]
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("models", type=Path)
    parser.add_argument("output", type=Path, help="new results directory")
    parser.add_argument("pages", nargs="+", type=Path)
    parser.add_argument("--edge", type=int, default=1024)
    parser.add_argument("--timeout", type=float, default=180)
    args = parser.parse_args()
    if not 640 <= args.edge <= 4096 or args.edge == 2048:
        parser.error("edge must be between 640 and 4096 and different from 2048")
    binary = str(args.binary.resolve(strict=True))
    model_dir = args.models.resolve(strict=True)
    for name, expected in MODELS.items():
        if digest(model_dir / name) != expected:
            raise ValueError(f"model SHA-256 mismatch: {name}")
    models = str(model_dir)
    args.output.mkdir(parents=True, exist_ok=False)
    results = []
    for index, page in enumerate(args.pages):
        page = page.resolve(strict=True)
        directory = args.output / f"{index:03d}"
        directory.mkdir()
        baseline = run(binary, models, page, directory, 2048, args.timeout)
        candidate = run(binary, models, page, directory, args.edge, args.timeout)
        same = baseline.get("xml_sha256") is not None and baseline.get("xml_sha256") == candidate.get("xml_sha256")
        row = {"page": str(page), "page_sha256": digest(page), "baseline": baseline, "candidate": candidate, "identical_xml": same}
        results.append(row)
        (args.output / "results.json").write_text(json.dumps(results, indent=2, ensure_ascii=False) + "\n")
        print(f"{page.name}: {baseline['status']} / {candidate['status']}, identical={same}", flush=True)


if __name__ == "__main__":
    main()
