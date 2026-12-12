import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[3] / "benchmarks/pipeline"))

import unittest
import copy
import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path

from compare_audio import compare


class CompareAudioTest(unittest.TestCase):
    def test_cli_exits_nonzero_for_incomparable_results(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            case = {"id": "a", "modelService": "mobimml-piano", "files": {
                "input": {"sha256": "wav"}, "performance_reference": {"sha256": "ref"}}}
            manifest = root / "manifest.json"
            manifest.write_text(json.dumps([case]))
            result = root / "result.json"
            result.write_text(json.dumps({"manifest_sha256": hashlib.sha256(manifest.read_bytes()).hexdigest(),
                                          "cases": [{"id": "a", "status": "ok"}]}))
            output = root / "comparison.json"
            command = [sys.executable, str(Path(__file__).resolve().parents[3] / "benchmarks/pipeline/compare_audio.py"),
                       "--before", str(result), "--after", str(result), "--before-manifest", str(manifest),
                       "--after-manifest", str(manifest), "--output", str(output)]
            self.assertEqual(subprocess.run(command, check=False).returncode, 1)
            self.assertFalse(json.loads(output.read_text())[0]["comparable"])

    def test_different_environment_is_not_comparable(self):
        case = {"id": "a", "modelService": "mobimml-piano", "midiNotation": {"engine": "ossia", "beatSource": "midi"},
                "files": {"input": {"sha256": "wav"}, "performance_reference": {"sha256": "ref"}}}
        result = {"audio_model_sha256": {"model": "hash"}, "audio_metrics_sha256": "audio", "metrics_sha256": "score", "runner_sha256": "runner", "backend_helper_sha256": "backend",
                  "engine_manifest_sha256": "engine", "platform": "one", "machine": "arch", "python": "3", "scoring_environment": {"mido": "1", "python": "3", "machine": "arch", "platform": "one"}, "cli_sha256": "cli",
                  "audio_service": "mobimml-piano", "cases": [{"id": "a", "status": "ok", "report": {"audioModel": {"runtime": "cpu"}}, "input_sha256": {"input": "wav", "performance_reference": "ref"}}]}
        changed = {**result, "engine_manifest_sha256": "different"}
        self.assertFalse(compare(result, changed, [case], [case])[0]["comparable"])

    def test_model_and_reference_must_match(self):
        case = {"id": "a", "modelService": "mobimml-piano", "midiNotation": {"engine": "ossia", "beatSource": "midi"},
                "files": {"input": {"sha256": "wav"}, "performance_reference": {"sha256": "ref"}}}
        result = {"audio_model_sha256": {"model": "hash"}, "audio_metrics_sha256": "audio", "metrics_sha256": "score", "runner_sha256": "runner", "backend_helper_sha256": "backend",
                  "engine_manifest_sha256": "engine", "platform": "os", "machine": "arch", "python": "3", "scoring_environment": {"mido": "1", "python": "3", "machine": "arch", "platform": "os"}, "cli_sha256": "cli",
                  "audio_service": "mobimml-piano", "cases": [{"id": "a", "status": "ok", "report": {"audioModel": {"runtime": "cpu"}}, "input_sha256": {"input": "wav", "performance_reference": "ref"}, "transcription_metrics": {"onset": {"f1": 0.5}}}]}
        result['musicxml_converter'] = 'lilypond'
        result['cases'][0]['musicxmlConverter'] = 'lilypond'
        result['cases'][0]['report']['musicxmlConverter'] = 'lilypond'
        self.assertTrue(compare(result, result, [case], [case])[0]["comparable"])
        result['cases'][0]['artifact_sha256'] = {'transcription.mid': 'midi'}
        other = copy.deepcopy(result)
        other['musicxml_converter'] = other['cases'][0]['musicxmlConverter'] = 'ossia'
        other['cases'][0]['report']['musicxmlConverter'] = 'ossia'
        self.assertFalse(compare(result, other, [case], [case])[0]['comparable'])
        self.assertTrue(compare(result, other, [case], [case], vary=['converter'])[0]['comparable'])
        other['cases'][0]['artifact_sha256']['transcription.mid'] = 'different'
        self.assertFalse(compare(result, other, [case], [case], vary=['converter'])[0]['comparable'])
        del other['cases'][0]['artifact_sha256']['transcription.mid']
        self.assertFalse(compare(result, other, [case], [case], vary=['converter'])[0]['comparable'])
        missing_observation = {**result, "cases": [{"id": "a", "status": "ok"}]}
        self.assertFalse(compare(result, missing_observation, [case], [case])[0]["comparable"])
        changed = {**result, "audio_model_sha256": {"model": "changed"}}
        self.assertFalse(compare(result, changed, [case], [case])[0]["comparable"])
        experiment = compare(result, changed, [case], [case], vary=["model"])[0]
        self.assertTrue(experiment["comparable"])
        self.assertEqual(experiment["mode"], "paired-experiment")
        self.assertEqual(experiment["changes"][0]["field"], "audio_model_sha256")
        self.assertFalse(compare(result, {**changed, "platform": "other"}, [case], [case], vary=["model"])[0]["comparable"])
        changed = {**case, "files": {**case["files"], "performance_reference": {"sha256": "other"}}}
        self.assertFalse(compare(result, result, [case], [changed])[0]["comparable"])

    def test_pedal_and_author_deltas_require_matching_reference_policies(self):
        case = {"id": "a", "modelService": "mobimml-piano", "midiNotation": {"engine": "ossia", "beatSource": "midi"},
                "files": {"input": {"sha256": "wav"}, "performance_reference": {"sha256": "ref"}}}
        row = {"id": "a", "status": "ok", "report": {"audioModel": {"runtime": "cpu"}},
               "input_sha256": {"input": "wav", "performance_reference": "ref"},
               "pedal_reference_policy": "key-release", "author_frame_reference_sha256": "labels",
               "transcription_pedal_metrics": {"reference_pedal_output_raw": {"onset_and_duration": {"f1": 0.7}}},
               "author_frame_metrics": {"author_frame_output_raw": {"onset_and_duration": {"f1": 0.8}}}}
        result = {"audio_model_sha256": {"model": "hash"}, "audio_metrics_sha256": "audio", "metrics_sha256": "score", "runner_sha256": "runner", "backend_helper_sha256": "backend",
                  "engine_manifest_sha256": "engine", "platform": "os", "machine": "arch", "python": "3", "scoring_environment": {"mido": "1", "python": "3", "machine": "arch", "platform": "os"}, "cli_sha256": "cli",
                  "audio_service": "mobimml-piano", "cases": [row]}
        result['musicxml_converter'] = 'lilypond'
        row['musicxmlConverter'] = row['report']['musicxmlConverter'] = 'lilypond'
        self.assertEqual(compare(result, result, [case], [case])[0]["author_frame_metrics"]["delta"], 0)
        changed = copy.deepcopy(result)
        changed["cases"][0]["author_frame_reference_sha256"] = "other"
        changed["cases"][0]["pedal_reference_policy"] = None
        comparison = compare(result, changed, [case], [case])[0]
        self.assertNotIn("author_frame_metrics", comparison)
        self.assertNotIn("transcription_pedal_metrics", comparison)

    def test_auto_requires_recorded_beat_model(self):
        case = {"id": "a", "modelService": "mobimml-piano", "midiNotation": {"engine": "ossia", "beatSource": "auto"},
                "files": {"input": {"sha256": "wav"}, "performance_reference": {"sha256": "ref"}}}
        result = {"audio_model_sha256": {"model": "hash"}, "audio_metrics_sha256": "audio", "metrics_sha256": "score", "runner_sha256": "runner", "backend_helper_sha256": "backend",
                  "engine_manifest_sha256": "engine", "platform": "os", "machine": "arch", "python": "3", "scoring_environment": {"mido": "1", "python": "3", "machine": "arch", "platform": "os"}, "cli_sha256": "cli",
                  "audio_service": "mobimml-piano", "cases": [{"id": "a", "status": "ok", "report": {"audioModel": {"runtime": "cpu"}}, "input_sha256": {"input": "wav", "performance_reference": "ref"}}]}
        result['musicxml_converter'] = 'lilypond'
        result['cases'][0]['musicxmlConverter'] = 'lilypond'
        result['cases'][0]['report']['musicxmlConverter'] = 'lilypond'
        self.assertFalse(compare(result, result, [case], [case])[0]["comparable"])
        result["beat_model_sha256"] = {"beat": "hash"}
        self.assertTrue(compare(result, result, [case], [case])[0]["comparable"])


if __name__ == "__main__":
    unittest.main()
