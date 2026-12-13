"""Check the fixed public validation panel against known development works."""

from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import unittest
from urllib.parse import unquote


ROOT = Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"


def work(case):
    url = case["files"]["reference_visual"]["url"]
    folder = unquote(url.split("afc815c75c42e83a79c03feb6da8a35e77d4c6b8/")[1]).rsplit("/", 1)[0]
    folder = re.sub("_no_.*", "", folder.lower())
    folder = re.sub("bach/(prelude|fugue)/", "bach/", folder)
    return re.sub(r"(sonatas/\d+)-.*", r"\1", folder)


class ValidationTest(unittest.TestCase):
    def test_panel_is_fixed_and_disjoint_by_work_and_content(self):
        path = ROOT / "corpus-piano-validation.json"
        cases = json.loads(path.read_text())
        self.assertEqual(hashlib.sha256(path.read_bytes()).hexdigest(),
                         "5d0a4dcf979d5889eab8683d0a5b32a08e989c9b65078938a30cf06038f4eb2f")
        self.assertEqual(Counter(Counter(map(work, cases)).values()), {1: 8, 2: 10})
        self.assertEqual(len({c["id"] for c in cases}), 28)
        self.assertEqual(len({c["files"]["input"]["sha256"] for c in cases}), 28)
        hashes = set()
        references = {}
        for case in cases:
            self.assertEqual(case["split"], "validation")
            self.assertEqual(case["midiNotation"], {"engine": "ossia", "beatSource": "beat-this"})
            refs = tuple(case["files"][key]["sha256"] for key in ("reference_visual", "reference_midi"))
            self.assertEqual(references.setdefault(work(case), refs), refs)
            hashes.update(f["sha256"] for f in case["files"].values())
        self.assertEqual(len(hashes), 92)
        for other in ROOT.glob("corpus*.json"):
            if other == path:
                continue
            for case in json.loads(other.read_text()):
                for f in case["files"].values():
                    self.assertNotIn(f["sha256"], hashes)
                if "asap-dataset/" in case["files"].get("reference_visual", {}).get("url", ""):
                    self.assertNotIn(work(case), references)


if __name__ == "__main__":
    unittest.main()
