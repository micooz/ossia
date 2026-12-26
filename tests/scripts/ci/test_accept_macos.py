import hashlib
import json
from pathlib import Path
import runpy
import tempfile
import unittest
import zipfile

accept = runpy.run_path("scripts/ci/accept-macos.py")["accept"]
arches = ["arm64", "x86_64"]
lock = {"targets": {"darwin-" + a: {"engineBuildId": a} for a in arches}}
env = {"GITHUB_SHA": "abc", "GITHUB_REF_NAME": "v1.2.3", "BINDING": "request", "DOCS_HASH": "docs"}


class CandidateTest(unittest.TestCase):
    def check(self, selected, corrupt=None, **changes):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            archive = root / "test.zip"
            with zipfile.ZipFile(archive, "w") as z:
                receipt = dict(sha="abc", tag="v1.2.3", binding="request", docs="docs", engines=arches)
                z.writestr("request.json", json.dumps({**receipt, **changes}))
                for arch in selected:
                    cpu = "aarch64" if arch == "arm64" else arch
                    sums = ""
                    for ext in ["app.zip", "dmg"]:
                        name = f"ossia_1.2.3_{cpu}-apple-darwin.{ext}"
                        data = name.encode()
                        sums += f"{hashlib.sha256(data).hexdigest()}  {name}\n"
                        z.writestr(arch + "/" + name, b"bad" if corrupt == arch else data)
                    z.writestr(arch + "/SHA256SUMS", sums)
            return accept(archive, root / "output", env, lock)

    def test_independent_fallback(self):
        self.assertEqual(self.check(arches), arches)
        self.assertEqual(self.check([]), [])
        for arch in arches:
            self.assertEqual(self.check([arch]), [arch])
            self.assertNotIn(arch, self.check(arches, corrupt=arch))
            self.assertEqual(len(self.check(arches, corrupt=arch)), 1)

    def test_reject_wrong_request(self):
        for key in ["sha", "tag", "binding", "docs", "engines"]:
            with self.assertRaises(ValueError):
                self.check(arches, **{key: "other"})


if __name__ == "__main__":
    unittest.main()
