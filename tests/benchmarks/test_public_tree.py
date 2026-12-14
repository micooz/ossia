"""Check the Git index, including files added with --force, before publication."""

from pathlib import Path
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[2]
LOCAL = (
    ".bench/", "benchmarks/internal/", "benchmarks/synthetic/",
    "tests/benchmarks/internal/", "tests/benchmarks/synthetic/",
    "benchmarks/dataset/data/", "benchmarks/cases/generated/",
    "benchmarks/suite/report/",
)
MEDIA = (".mid", ".midi", ".wav", ".flac", ".mp3", ".ogg", ".png", ".jpg", ".jpeg", ".pdf",
         ".parquet", ".tar", ".gz", ".zip", ".ly", ".mxl")


def restricted(path):
    if path.startswith(LOCAL):
        return True
    if not path.startswith(("benchmarks/", "tests/benchmarks/")):
        return False
    return (path.endswith(MEDIA) or "/private/" in path
            or (path.startswith("benchmarks/cases/") and "/report/" in path))


class PublicTreeTests(unittest.TestCase):
    def test_index_excludes_local_assets(self):
        files = subprocess.check_output(["git", "ls-files", "-z"], cwd=ROOT).decode().split("\0")
        self.assertEqual([path for path in files if restricted(path.lower())], [])
        for folder in LOCAL:
            subprocess.run(["git", "check-ignore", "--no-index", "-q", folder + "probe"], cwd=ROOT, check=True)

    def test_manifests_cannot_embed_local_generation_data(self):
        # Print matching paths only. Keep the contents out of CI logs.
        result = subprocess.run([
            "git", "grep", "--cached", "-IlE",
            '"(seed|seeds|random_seed)"[[:space:]]*:|data/private/|synthetic-development|synthetic-holdout',
            "--", "benchmarks/*.json", "tests/benchmarks/*.json",
        ], cwd=ROOT, capture_output=True, text=True)
        self.assertEqual(result.returncode, 1, result.stdout or result.stderr)


if __name__ == "__main__":
    unittest.main()
