"""Extract pinned OpenScore pages and references from the dataset parquet."""

import argparse
import hashlib
import json
from pathlib import Path

import pyarrow.parquet as pq


ROOT = Path(__file__).resolve().parents[4]
PARQUET_SHA256 = "b934b0e631dc4d81fb124f055997a636791df1dc7b0fd77beeeb3828b1de1666"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def prepare(parquet, output):
    if digest(parquet.read_bytes()) != PARQUET_SHA256:
        raise ValueError("OpenScore test parquet hash mismatch")
    cases = json.loads((ROOT / "benchmarks/cases/omr/openscore/cases.json").read_text())
    catalog_bytes = (ROOT / "benchmarks/dataset/metadata/openscore/catalog.json").read_bytes()
    if digest(catalog_bytes) != cases["dataset_manifest_sha256"]:
        raise ValueError("catalog hash mismatch")
    catalog = {item["path"]: item for item in json.loads(catalog_bytes)["files"]}
    rows = pq.read_table(parquet).to_pylist()
    output = output.resolve()
    for case in cases["cases"]:
        row = rows[case["row_index"]]
        if row["score_id"] != case["score_id"] or row["corpus"] != "lieder" or row["page"] != 1:
            raise ValueError(f"page identity mismatch: {case['id']}")
        for role, data in (("jpg", row["image"]["bytes"]), ("musicxml", row["musicxml"].encode())):
            relative = case["files"][role]
            target = (output / relative).resolve()
            if not target.is_relative_to(output):
                raise ValueError("sample path escapes data directory")
            expected = catalog[relative]
            if len(data) != expected["bytes"] or digest(data) != expected["sha256"]:
                raise ValueError(f"sample hash mismatch: {relative}")
            if target.exists() and target.read_bytes() != data:
                raise ValueError(f"existing sample has unexpected content: {target}")
            target.parent.mkdir(parents=True, exist_ok=True)
            if not target.exists():
                target.write_bytes(data)
        print(case["id"], flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("parquet", type=Path)
    parser.add_argument("--data-dir", type=Path, default=ROOT / "benchmarks/dataset/data")
    args = parser.parse_args()
    prepare(args.parquet, args.data_dir)
