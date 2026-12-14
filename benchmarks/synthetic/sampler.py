"""Render note events with the project's licensed instrument samples."""

import hashlib
import json
import math
import struct
import subprocess


def render(timed, total, rate, root, ffmpeg, instrument="piano"):
    catalog_path = root / "manifest.json"
    catalog = json.loads(catalog_path.read_text())
    bank = catalog["instruments"][instrument]
    decoded = {}
    hashes = {}
    attacks = {}
    result = [0.0] * total
    for start, end, pitch, *velocity in timed:
        level = velocity[0] if velocity else 80
        sample = min(bank["samples"], key=lambda item: abs(item["pitch"] - pitch))
        if instrument == "drums":
            sample = next(s for s in bank["samples"] if s["pitch"] == pitch and s["minVelocity"] <= level <= s["maxVelocity"])
        path = (root / sample["ogg"]).resolve()
        if not path.is_relative_to(root.resolve()):
            raise ValueError("sample path escapes audio root")
        if path not in decoded:
            raw = subprocess.run([str(ffmpeg), "-v", "error", "-i", str(path), "-ac", "1", "-ar", str(rate),
                                  "-f", "f32le", "-"], check=True, capture_output=True).stdout
            if len(raw) % 4 or not raw:
                raise ValueError(f"invalid decoded piano sample: {path}")
            decoded[path] = struct.unpack(f"<{len(raw) // 4}f", raw)
            hashes[sample["ogg"]] = hashlib.sha256(path.read_bytes()).hexdigest()
        data = decoded[path]
        ratio = 2 ** ((pitch - sample["pitch"]) / 12)
        calibration_key = f"{sample['ogg']}:{pitch}"
        if calibration_key not in attacks:
            peak = max(map(abs, data[:max(1, int(rate * 0.2 * ratio))]), default=0)
            if peak == 0:
                raise ValueError(f"sample has no measurable attack: {path}")
            first = next((i for i, value in enumerate(data) if abs(value) >= peak * 0.01), None)
            if first is None:
                raise ValueError(f"sample attack unavailable: {path}")
            attacks[calibration_key] = round(first / ratio / rate * 1000, 3)
        if instrument == "drums":
            end = min(total, start + len(data))
        for offset in range(end - start):
            index = offset * ratio
            left = int(index)
            if left + 1 >= len(data):
                break
            value = data[left] + (data[left + 1] - data[left]) * (index - left)
            release = min(1.0, (end - start - offset) / (0.03 * rate))
            result[start + offset] += value * (level / 80) * 0.15 * release
    peak = max((abs(value) for value in result), default=0)
    if not math.isfinite(peak) or peak == 0:
        raise ValueError("empty or nonfinite sampled audio")
    if peak > 0.95:
        result = [value * 0.95 / peak for value in result]
    return result, {"synthesis": f"sampled {instrument}", "license": bank["license"], "source": bank["source"] if "source" in bank else bank["sources"],
                    "catalog_sha256": hashlib.sha256(catalog_path.read_bytes()).hexdigest(),
                    "sample_sha256": hashes, "sample_rate": rate, "sample_attack_ms": attacks,
                    "attack_method": "first decoded sample at 1% of first 200ms peak; isolated sample"}
