import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/omr"))

import hashlib
import json
from pathlib import Path
import unittest


class CatalogTest(unittest.TestCase):
    def test_case_manifest_pins_current_sample_catalog(self):
        root = Path(__file__).resolve().parents[4]
        cases = json.loads((root / "benchmarks/cases/omr/cases.json").read_text())
        catalog = root / cases["dataset_manifest"]
        self.assertEqual(hashlib.sha256(catalog.read_bytes()).hexdigest(), cases["dataset_manifest_sha256"])

    def test_openscore_case_manifest_pins_current_catalog(self):
        root = Path(__file__).resolve().parents[4]
        cases = json.loads((root / "benchmarks/cases/omr/openscore/cases.json").read_text())
        catalog = root / cases["dataset_manifest"]
        self.assertEqual(hashlib.sha256(catalog.read_bytes()).hexdigest(), cases["dataset_manifest_sha256"])


if __name__ == "__main__":
    unittest.main()
