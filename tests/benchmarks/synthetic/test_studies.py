from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "benchmarks/synthetic"))
from studies import GROUPS, attacks, create, notation


class StudyTests(unittest.TestCase):
    def test_scores_and_performance_references(self):
        self.assertEqual(len(GROUPS), 8)
        for group in GROUPS:
            for variant in range(4):
                score = create(group, variant, 10 + variant)
                ly, xml = notation(score)
                self.assertEqual(len(xml.findall("part")), len(score["parts"]))
                self.assertEqual(ly.count(r"\pageBreak"), int(group == "form"))
                count = sum(len(e["pitches"]) for e in score["events"])
                self.assertEqual(len(attacks(score)), count - int(group == "syncopation"))
                for i in range(len(score["parts"])):
                    self.assertEqual(
                        sum(e["duration"] for e in score["events"] if e["part"] == i), score["length"]
                    )
