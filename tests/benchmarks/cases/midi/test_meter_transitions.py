from fractions import Fraction
from io import BytesIO
import json
from pathlib import Path
import sqlite3
import sys
import unittest

import mido

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "benchmarks/cases/midi"))
from meter_transitions import CATALOG, aligned_onsets, cases, check_measures, jazz


class TransitionTests(unittest.TestCase):
    def test_challenge_works_do_not_cross_previous_splits(self):
        catalog = json.loads(CATALOG.read_bytes())
        selected = cases(catalog)
        self.assertEqual(len(selected), 15)
        self.assertEqual({r.panel for r in selected}, {"pianocore", "wjazzd"})
        catalog["cases"].append(catalog["cases"][0])
        with self.assertRaises(ValueError):
            cases(catalog)

    def test_jazz_labels_stay_out_of_midi_and_must_agree_with_bar_lengths(self):
        db = sqlite3.connect(":memory:")
        db.executescript("""
            CREATE TABLE beats (melid,bar,beat,onset,signature);
            CREATE TABLE melody (melid,eventid,bar,beat,onset,pitch,duration,num,denom);
            INSERT INTO beats VALUES (1,1,1,0,'2/4'), (1,1,2,0.5,''), (1,2,1,1,'3/4');
            INSERT INTO melody VALUES (1,1,1,2,0.5,64,0.000023,2,4),(1,2,2,1,1,60,0.4,3,4);
        """)
        midi, marks = jazz(db, 1)
        self.assertEqual(marks[-1], (1, "db,3/4"))
        track = mido.MidiFile(file=BytesIO(midi)).tracks[0]
        self.assertFalse(any(e.type == "time_signature" for e in track))
        self.assertEqual(track[1].time, 1)
        db.execute("DELETE FROM beats WHERE beat=2")
        with self.assertRaisesRegex(ValueError, "numbering"):
            jazz(db, 1)
        db.close()

    def test_signature_order_without_correct_positions_is_rejected(self):
        def measure(n):
            return f"<measure><attributes><time><beats>{n}</beats><beat-type>4</beat-type></time></attributes></measure>"
        blob = ("<score-partwise><part>"+measure(4)+measure(3)+"</part></score-partwise>").encode()
        check_measures(blob, [(0, 4, 4), (4, 3, 4)])
        with self.assertRaisesRegex(ValueError, "positions"):
            check_measures(blob, [(0, 4, 4), (8, 3, 4)])

    def test_only_raw_matched_onsets_can_be_anchors(self):
        source = {60: [(1., Fraction(2))]}
        performed = {60: [(1.1, Fraction(4))]}
        pair = dict(score_idx=[0],perf_idx=[0],score_pitch=[60],perf_pitch=[60],
                    score_times=[[1.]],perf_times=[[1.1005]])
        self.assertEqual(aligned_onsets(source, performed, pair), {2: [1.1]})
        pair["perf_times"]=[[1.15]]
        with self.assertRaisesRegex(ValueError, "insufficient"):
            aligned_onsets(source, performed, pair)
