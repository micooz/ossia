import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "benchmarks/suite"))
import iterations as history
from dashboard import comparisons
from samples import canonical, digest, load


class IterationTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.home = Path(temp.name).resolve()
        self.enterContext(patch.object(history, "HOME", self.home))
        self.row = {
            "route": "musicxml",
            "cohort": "fixtures",
            "model": "MusicXML",
            "converter": "ossia",
            "timing": "",
            "mode": "original",
            "hint": "",
            "work": "w",
            "case": "c",
            "input": "x",
            "ok": False,
            "stage": "conversion",
            "controls": {"scorer": "v1"},
            "scores": {"f1": 0},
            "index": 1,
        }

    def create(self, name, baseline=None):
        root = self.home / name
        (root / "snapshots").mkdir(parents=True)
        inventory = {"cases": 1, "routes": {"musicxml": 1}, "checks": 0}
        suite = {
            "version": 2,
            "name": "daily",
            "tasks": [{"id": "test", "kind": "musicxml"}],
            "inventory": inventory,
        }
        if baseline:
            suite["baseline"] = baseline
        (root / "suite.json").write_text(canonical(suite))
        (root / "report.html").write_text("test")
        (root / "report.json").write_text("{}")
        snapshot = {
            "version": 2,
            "profile": "daily",
            "rows": [self.row],
            "checks": [],
            "inventory": inventory,
            "measured": len(name),
        }
        (root / history.SNAPSHOT).write_text(canonical(snapshot))
        task = {
            "status": "measured-failures",
            "directory": str(root),
            "result_sha256": digest(root / "report.json"),
        }
        state = {
            "status": "complete",
            "source": {"commit": "abc"},
            "tasks": {"test": task},
            "suite_sha256": history.fingerprint(suite),
            "published": {p: digest(root / p) for p in ["report.html", history.SNAPSHOT]},
        }
        (root / "state.json").write_text(canonical(state))
        return root

    def configure(self, **kwargs):
        args = SimpleNamespace(
            **dict(
                {
                    "profile": "daily",
                    "suite_name": None,
                    "route": "musicxml",
                    "output": None,
                    "baseline": None,
                    "resume": False,
                },
                **kwargs,
            )
        )
        history.configure(args)
        return args

    def test_pinned_scope_resume_and_one_off(self):
        first = self.create("one")
        history.register(first)
        name = "daily-musicxml"
        original = digest(first / history.SNAPSHOT)
        second = self.create("second", original)
        history.register(second)
        history.register(second)
        self.assertEqual(len(history.catalog()[name]["runs"]), 2)
        self.assertEqual(self.configure().baseline, history.blob(original))
        self.assertIsNone(self.configure(route=None).baseline)
        self.assertIsNone(self.configure(profile="full").baseline)
        self.assertIsNone(self.configure(suite_name="input-limits").baseline)
        custom = second / history.SNAPSHOT
        self.assertEqual(self.configure(baseline=custom).baseline, custom)
        self.assertEqual(history.catalog()[name]["baseline"], 1)
        history.pin(name, 2)
        self.assertEqual(self.configure().baseline, history.blob(digest(custom)))
        self.assertEqual(self.configure(output=second, resume=True).baseline, history.blob(original))
        self.assertIsNone(self.configure(output=first, resume=True).baseline)
        self.assertEqual(history.catalog()[name]["runs"][1]["compared"], original)
        with self.assertRaises(ValueError):
            history.pin(name, 0)
        self.assertEqual(history.catalog()[name]["baseline"], 2)

    def test_auto_directory_is_new_and_history_links_are_relative(self):
        first = self.configure().output
        self.assertFalse(first.exists())
        self.assertNotEqual(first, self.configure().output)
        self.assertEqual(first.parent, self.home / "iterations/daily-musicxml/runs")
        root = self.create("a #b")
        history.register(root, "</script><script>oops()")
        link = history.history_link(first, load(root / "suite.json"))
        self.assertEqual(link, "../../../../index.html?scope=daily-musicxml")
        html = (self.home / "index.html").read_text()
        self.assertEqual(html.count("</script>"), 1)
        self.assertIn("a%20%23b/report.html", html)
        self.assertIn(
            "a%20%23b/report.html", (self.home / "iterations/daily-musicxml/latest.html").read_text()
        )

    def test_report_switcher_updates_older_views_and_resolves_across_scopes(self):
        history.register(self.create("first"))
        path = self.home / history.view_path("daily-musicxml", 1)
        first_view = path.read_bytes()
        history.register(self.create("second"))
        self.assertNotEqual(first_view, path.read_bytes())
        history.pin("daily-musicxml", 2)
        groups = history.catalog()
        groups["full"] = {"baseline": 1, "runs": groups["daily-musicxml"]["runs"][:1]}
        reports = history.report_links(groups)
        self.assertEqual(reports["daily-musicxml"]["baseline"], 2)
        self.assertEqual(len(reports["daily-musicxml"]["runs"]), 2)
        for source in groups:
            parent = (self.home / history.view_path(source, 1)).parent
            for name, group in reports.items():
                for run in group["runs"]:
                    expected = self.home / history.view_path(name, run["id"])
                    self.assertEqual((parent / run["href"]).resolve(), expected)
                    self.assertNotIn("rows", run)

    def test_refresh_rebuilds_offline_views_without_changing_frozen_reports(self):
        root = self.create("archive")
        history.register(root, "First")
        view = self.home / history.view_path("daily-musicxml", 1)
        original = (root / "report.html").read_bytes()
        snapshot = (root / history.SNAPSHOT).read_bytes()
        expected = view.read_bytes()
        self.assertNotEqual(expected, original)
        view.write_text("outdated")
        history.save(history.catalog())
        self.assertEqual(view.read_bytes(), expected)
        self.assertEqual((root / "report.html").read_bytes(), original)
        self.assertEqual((root / history.SNAPSHOT).read_bytes(), snapshot)
        history.validate(root)

    def test_incomplete_and_modified_runs_cannot_enter_history(self):
        for name in ("state.json", "report.json", "report.html", "suite.json", history.SNAPSHOT):
            root = self.create("bad-" + Path(name).name)
            path = root / name
            if name == "state.json":
                path.write_text(canonical(dict(load(path), status="interrupted")))
            elif name == "suite.json":
                path.write_text(canonical(dict(load(path), name="full")))
            else:
                path.write_text("changed")
            with self.assertRaises(ValueError):
                history.register(root)
        self.assertFalse(history.catalog())

    def test_corrupt_archive_blocks_promotion_and_baseline_use(self):
        root = self.create("first")
        history.register(root)
        history.register(self.create("second"))
        history.blob(digest(root / history.SNAPSHOT)).write_text("changed")
        with self.assertRaisesRegex(ValueError, "snapshot changed"):
            self.configure()
        with self.assertRaisesRegex(ValueError, "snapshot changed"):
            history.pin("daily-musicxml", 2)
        self.assertEqual(history.catalog()["daily-musicxml"]["baseline"], 1)

    def test_duplicate_rows_and_auto_model_changes(self):
        a = dict(self.row, timing="auto", used=["beat-this"])
        b = dict(a, used=None)
        for left, right in [(a, b), (b, a)]:
            self.assertFalse(comparisons([right], [left]))
        with self.assertRaisesRegex(ValueError, "duplicate"):
            history.compact({"rows": [a, a]})
