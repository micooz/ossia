import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[3] / "benchmarks/dataset"))

import hashlib
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import zipfile

import fetch_kraisler


class Response(io.BytesIO):
    def __init__(self, payload, start, end):
        super().__init__(payload[start:end + 1])
        self.status = 206
        self.headers = {"Content-Range": f"bytes {start}-{end}/{len(payload)}"}


class KraislerFetchTest(unittest.TestCase):
    def test_range_fetch_pins_member_and_reuses_local_file(self):
        buffer = io.BytesIO()
        with zipfile.ZipFile(buffer, "w", zipfile.ZIP_DEFLATED) as archive:
            archive.writestr("KRAISLER/01.mid", b"known midi bytes")
        payload = buffer.getvalue()
        def open_range(request, timeout):
            value = request.get_header("Range").removeprefix("bytes=")
            start, end = map(int, value.split("-"))
            return Response(payload, start, end)
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "metadata/kraisler").mkdir(parents=True)
            entry = {"path": "benchmark/kraisler/01.mid", "member": "KRAISLER/01.mid",
                     "bytes": 16, "sha256": hashlib.sha256(b"known midi bytes").hexdigest()}
            (root / "metadata/kraisler/catalog.json").write_text(json.dumps({
                "archive": {"url": "https://example.test/archive.zip", "bytes": len(payload)}, "files": [entry]}))
            with patch.object(fetch_kraisler, "ROOT", root), patch("urllib.request.urlopen", side_effect=open_range) as request:
                fetch_kraisler.run(root / "data")
                self.assertEqual((root / "data" / entry["path"]).read_bytes(), b"known midi bytes")
                self.assertGreater(request.call_count, 0)
                request.reset_mock()
                fetch_kraisler.run(root / "data", verify_only=True)
                request.assert_not_called()
                (root / "data" / entry["path"]).write_bytes(b"bad")
                with self.assertRaisesRegex(ValueError, "unexpected content"):
                    fetch_kraisler.run(root / "data")

    def test_wrong_content_range_is_rejected(self):
        response = Response(b"1234", 0, 3)
        response.headers["Content-Range"] = "bytes 0-3/5"
        with patch("urllib.request.urlopen", return_value=response):
            with self.assertRaisesRegex(ValueError, "unexpected archive range"):
                fetch_kraisler.RangeReader("https://example.test", 4).read(4)


if __name__ == "__main__":
    unittest.main()
