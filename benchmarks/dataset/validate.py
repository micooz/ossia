"""Validate dataset provenance and detect leakage between splits."""

import argparse
from datetime import date
import hashlib
import json
from pathlib import Path


def validate(document, root=None):
    if document.get("version") != 1 or not isinstance(document.get("cases"), list):
        raise ValueError("expected version 1 and a cases list")
    cases = document["cases"]
    ids = set()
    groups = {}
    hashes = {}
    for case in cases:
        case_id = case.get("id")
        if not case_id or case_id in ids:
            raise ValueError(f"missing or duplicate case id: {case_id}")
        ids.add(case_id)
        split = case.get("split")
        if split not in ("development", "test"):
            raise ValueError(f"{case_id}: invalid split")
        if case.get("kind") not in ("synthetic", "real"):
            raise ValueError(f"{case_id}: invalid kind")
        sources = case.get("source_groups")
        if not isinstance(sources, list) or not sources or any(not isinstance(x, str) or not x for x in sources):
            raise ValueError(f"{case_id}: missing source groups")
        for source in sources:
            if source in groups and groups[source] != split:
                raise ValueError(f"{case_id}: source group {source} crosses splits")
            groups[source] = split
        files = case.get("files")
        if not isinstance(files, dict) or not files:
            raise ValueError(f"{case_id}: missing files")
        for info in files.values():
            if not isinstance(info, dict) or not isinstance(info.get("path"), str) or not info["path"]:
                raise ValueError(f"{case_id}: invalid file entry")
            sha = info.get("sha256")
            if not isinstance(sha, str) or len(sha) != 64 or any(c not in "0123456789abcdef" for c in sha):
                raise ValueError(f"{case_id}: invalid SHA-256")
            if sha in hashes and hashes[sha] != split:
                raise ValueError(f"{case_id}: file hash crosses splits")
            hashes[sha] = split
        if case["kind"] == "real":
            source = case.get("source", {})
            for key in ("url", "license"):
                if not source.get(key):
                    raise ValueError(f"{case_id}: missing real source {key}")
            if source.get("first_publication"):
                date.fromisoformat(source["first_publication"])
                if not source.get("publication_evidence"):
                    raise ValueError(f"{case_id}: missing publication evidence")
            for model in case.get("models", []):
                status = model.get("overlap")
                if status not in ("post-training-evidence", "known-overlap", "unknown"):
                    raise ValueError(f"{case_id}: invalid training overlap")
                if not model.get("model") or not model.get("version") or not model.get("checked_on"):
                    raise ValueError(f"{case_id}: incomplete model assessment")
                date.fromisoformat(model["checked_on"])
                if status != "unknown" and not model.get("evidence"):
                    raise ValueError(f"{case_id}: overlap assessment needs evidence")
                if status == "post-training-evidence":
                    cutoff = model.get("training_cutoff") or model.get("release_date")
                    if not source.get("first_publication") or not cutoff or date.fromisoformat(source["first_publication"]) <= date.fromisoformat(cutoff):
                        raise ValueError(f"{case_id}: source does not postdate model cutoff")
        if root is not None:
            for file in files.values():
                path = (root / file["path"]).resolve()
                if not path.is_relative_to(root.resolve()):
                    raise ValueError(f"{case_id}: file outside dataset")
                digest = hashlib.sha256(path.read_bytes()).hexdigest()
                if digest != file["sha256"]:
                    raise ValueError(f"{case_id}: hash mismatch: {path}")
    return {"cases": len(cases), "source_groups": len(groups)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path, nargs="+")
    parser.add_argument("--data-dir", type=Path)
    args = parser.parse_args()
    documents = [json.loads(path.read_text()) for path in args.manifest]
    if args.data_dir is not None and len(documents) != 1:
        parser.error("--data-dir supports one manifest at a time")
    combined = {"version": 1, "cases": [case for document in documents for case in document["cases"]]}
    print(json.dumps(validate(combined, args.data_dir)))


if __name__ == "__main__":
    main()
