#!/usr/bin/env python3
"""Compare upstream homr with a running Ossia backend's complete conversion."""

import argparse
import json
import shutil
from pathlib import Path

from compare import digest, output_info, run


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--homr", type=Path, required=True)
    parser.add_argument("--ossia", type=Path, required=True)
    parser.add_argument("--home", type=Path, required=True)
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--backend-pid", type=int, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("images", type=Path, nargs="+")
    args = parser.parse_args()
    if args.repeats < 1:
        parser.error("--repeats must be positive")
    args.output.mkdir(parents=True, exist_ok=False)
    homr = args.homr.resolve(strict=True)
    ossia = args.ossia.resolve(strict=True)
    home = args.home.resolve(strict=True)
    report = {"backend_pid": args.backend_pid, "runs": []}
    for image in args.images:
        image = image.resolve(strict=True)
        for repeat in range(args.repeats):
            order = ["upstream", "ossia"] if repeat % 2 == 0 else ["ossia", "upstream"]
            pair = {"sample": image.name, "input_sha256": digest(image.read_bytes()), "repeat": repeat + 1}
            for kind in order:
                directory = (args.output / f"{image.stem}-{repeat + 1}-{kind}").resolve()
                directory.mkdir()
                source = directory / f"input{image.suffix}"
                shutil.copyfile(image, source)
                if kind == "upstream":
                    result = run([str(homr), "--no-title", str(source)], directory)
                    output = source.with_suffix(".musicxml")
                else:
                    request = json.dumps({"path": str(source), "modelService": "homr", "waitMs": 30000})
                    command = [str(ossia), "--home", str(home), "--port", str(args.port), "convert", request]
                    result = run(command, directory, args.backend_pid)
                    output = directory / "input.musicxml"
                    if result["exit_code"] == 0:
                        reply = json.loads((directory / "process.log").read_text())
                        result["job_state"] = reply.get("state")
                        result["score_status"] = (reply.get("result") or {}).get("status")
                        result["error"] = reply.get("error")
                        source_path = (reply.get("result") or {}).get("omrSource")
                        if source_path:
                            shutil.copyfile(source_path, output)
                if result["exit_code"] == 0 and output.is_file():
                    result.update(output_info(output))
                pair[kind] = result
            pair["same_bytes"] = ("sha256" in pair["upstream"]
                                  and pair["upstream"]["sha256"] == pair["ossia"].get("sha256"))
            report["runs"].append(pair)
            print(json.dumps(pair, ensure_ascii=False), flush=True)
    (args.output / "results.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
