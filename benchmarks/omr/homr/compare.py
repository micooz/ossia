#!/usr/bin/env python3
"""Compare upstream homr with Ossia's native ONNX pipeline."""

import argparse
import copy
import hashlib
import json
import os
import platform
import signal
import shutil
import subprocess
import time
import xml.etree.ElementTree as ET
from pathlib import Path

import psutil


def digest(data):
    return hashlib.sha256(data).hexdigest()


def run(command, directory, backend_pid=None):
    log = directory / "process.log"
    started = time.monotonic()
    peak_rss = 0
    cpu_times = {}
    initial_cpu = 0
    baseline_rss = 0
    if backend_pid is not None:
        backend = psutil.Process(backend_pid)
        times = backend.cpu_times()
        initial_cpu = times.user + times.system
        baseline_rss = backend.memory_info().rss
    with log.open("wb") as stream:
        process = subprocess.Popen(
            command, stdout=stream, stderr=subprocess.STDOUT, start_new_session=os.name != "nt"
        )
        try:
            root = psutil.Process(process.pid)
            while process.poll() is None:
                try:
                    processes = [root, *root.children(recursive=True)]
                    if backend_pid is not None:
                        processes += [backend, *backend.children(recursive=True)]
                except (psutil.NoSuchProcess, psutil.AccessDenied):
                    processes = []
                total_rss = 0
                seen = set()
                for child in processes:
                    try:
                        with child.oneshot():
                            key = (child.pid, child.create_time())
                            if key in seen:
                                continue
                            seen.add(key)
                            times = child.cpu_times()
                            cpu_times[key] = max(cpu_times.get(key, 0), times.user + times.system)
                            total_rss += child.memory_info().rss
                    except (psutil.NoSuchProcess, psutil.AccessDenied):
                        pass
                peak_rss = max(peak_rss, total_rss)
                time.sleep(0.05)
        finally:
            if process.poll() is None:
                if os.name != "nt":
                    os.killpg(process.pid, signal.SIGTERM)
                else:
                    process.terminate()
                process.wait()
    return {
        "exit_code": process.returncode,
        "wall_seconds": round(time.monotonic() - started, 3),
        "sampled_peak_tree_rss_bytes": peak_rss,
        "sampled_tree_cpu_seconds": round(max(0, sum(cpu_times.values()) - initial_cpu), 3),
        "backend_baseline_rss_bytes": baseline_rss,
    }


def output_info(path):
    data = path.read_bytes()
    root = ET.fromstring(data)
    canonical = ET.canonicalize(ET.tostring(root, encoding="unicode"))
    normalized = copy.deepcopy(root)
    for part in normalized.findall("part"):
        measure = part.find("measure")
        if measure is None:
            continue
        children = list(measure)
        if (len(children) >= 2 and children[0].tag == children[1].tag == "attributes"
                and not children[0].attrib and not children[1].attrib
                and children[0].find("divisions") is not None
                and all(child.tag in {"divisions", "staves", "part-symbol"} for child in children[0])
                and all(child.tag in {"clef", "key", "time"} for child in children[1])):
            children[0].extend(list(children[1]))
            measure.remove(children[1])
    normalized_xml = ET.canonicalize(ET.tostring(normalized, encoding="unicode"))
    return {
        "sha256": digest(data),
        "canonical_sha256": digest(canonical.encode()),
        "normalized_sha256": digest(normalized_xml.encode()),
        "parts": len(root.findall("part")),
        "measures": len(root.findall(".//measure")),
        "notes": len(root.findall(".//note")),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--homr", type=Path, required=True)
    parser.add_argument("--native", type=Path, required=True)
    parser.add_argument("--models", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("images", type=Path, nargs="+")
    args = parser.parse_args()
    if args.repeats < 1:
        parser.error("--repeats must be positive")
    args.output.mkdir(parents=True, exist_ok=False)
    homr = args.homr.resolve(strict=True)
    native = args.native.resolve(strict=True)
    models = args.models.resolve(strict=True)
    report = {"platform": platform.platform(), "processor": platform.processor(), "runs": []}
    for image in args.images:
        image = image.resolve(strict=True)
        for repeat in range(args.repeats):
            order = ["upstream", "ossia"] if repeat % 2 == 0 else ["ossia", "upstream"]
            pair = {"sample": image.name, "input_sha256": digest(image.read_bytes()), "repeat": repeat + 1}
            for kind in order:
                directory = args.output / f"{image.stem}-{repeat + 1}-{kind}"
                directory.mkdir()
                source = directory / f"input{image.suffix}"
                shutil.copyfile(image, source)
                output = directory / "input.musicxml"
                command = ([str(homr), "--no-title", str(source)] if kind == "upstream"
                           else [str(native), str(models), str(output), str(source)])
                result = run(command, directory)
                if result["exit_code"] == 0 and output.is_file():
                    result.update(output_info(output))
                pair[kind] = result
            pair["same_xml"] = ("canonical_sha256" in pair["upstream"]
                                and pair["upstream"]["canonical_sha256"] == pair["ossia"].get("canonical_sha256"))
            pair["same_normalized_xml"] = ("normalized_sha256" in pair["upstream"]
                                           and pair["upstream"]["normalized_sha256"] == pair["ossia"].get("normalized_sha256"))
            pair["same_bytes"] = ("sha256" in pair["upstream"]
                                  and pair["upstream"]["sha256"] == pair["ossia"].get("sha256"))
            report["runs"].append(pair)
            print(json.dumps(pair, ensure_ascii=False), flush=True)
    (args.output / "results.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
