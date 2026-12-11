import unittest

from generate import paired_scores
from panels import field, sample_key


def case(sample, reference, score):
    return {"input_sha256": {"input": sample, "reference_midi": reference}, "f1": score}


class PairedScoresTest(unittest.TestCase):
    def test_compares_the_same_scored_inputs_and_references(self):
        rows = {
            "A": [case("a", "x", 0.8), case("b", "y", 1.0), case("c", "z", 0.3)],
            "B": [case("a", "x", 0.0), case("b", "y", None), case("c", "other", 0.5)],
            "Failed": [case("a", "x", None)],
        }
        scores = list(paired_scores(rows, sample_key("reference_midi"), field("f1")))
        self.assertEqual(scores, [(0.8, 3, 1), (0.0, 2, 1), (None, 0, 0)])

    def test_reports_missing_pair_without_inventing_a_score(self):
        rows = {"A": [case("a", "x", 0.9)], "B": [case("b", "x", 0.2)]}
        scores = list(paired_scores(rows, sample_key("reference_midi"), field("f1")))
        self.assertEqual(scores, [(None, 1, 0), (None, 1, 0)])


if __name__ == "__main__":
    unittest.main()
