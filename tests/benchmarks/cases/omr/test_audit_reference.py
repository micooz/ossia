import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/omr"))

import unittest
import xml.etree.ElementTree as ET

from audit_reference import validate_reference


class ReferenceAuditTest(unittest.TestCase):
    def test_every_part_requires_unique_page_prefix(self):
        valid = ET.fromstring("<score-partwise><part><measure number='1'/><measure number='2'/></part>"
                              "<part><measure number='1'/><measure number='2'/></part></score-partwise>")
        self.assertEqual(validate_reference(valid, ["1", "2"], "sample"), 2)
        valid.findall("part")[1].findall("measure")[1].set("number", "1")
        with self.assertRaisesRegex(ValueError, "unique contiguous prefix"):
            validate_reference(valid, ["1", "2"], "sample")
        with self.assertRaisesRegex(ValueError, "no parts"):
            validate_reference(ET.fromstring("<score-partwise/>"), ["1"], "sample")


if __name__ == "__main__":
    unittest.main()
