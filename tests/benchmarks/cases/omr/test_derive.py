import sys as _sys
from pathlib import Path as _Path

_sys.path.insert(0, str(_Path(__file__).resolve().parents[4] / "benchmarks/cases/omr"))

import io
import tempfile
import unittest
from pathlib import Path

from PIL import Image

from derive import derive, image_pdf


class DeriveTest(unittest.TestCase):
    def test_pdf_has_fixed_page_count_and_is_reproducible(self):
        image = io.BytesIO()
        Image.new("RGB", (20, 30), "white").save(image, "JPEG")
        pdf = image_pdf(image.getvalue(), 2)
        self.assertEqual(pdf, image_pdf(image.getvalue(), 2))
        self.assertIn(b"/Count 2", pdf)
        self.assertEqual(pdf.count(b"/Type /Page "), 2)

    def test_grayscale_jpeg_uses_gray_color_space(self):
        image = io.BytesIO()
        Image.new("L", (20, 30), 255).save(image, "JPEG")
        self.assertIn(b"/ColorSpace /DeviceGray", image_pdf(image.getvalue(), 1))

    def test_low_resolution_preserves_reference_and_scales(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            original = root / "original.jpg"
            Image.new("RGB", (100, 150), "white").save(original)
            data = original.read_bytes()
            target = derive(original, "low-resolution", root)
            self.assertEqual(original.read_bytes(), data)
            with Image.open(target) as image:
                self.assertEqual(image.size, (40, 60))


if __name__ == "__main__":
    unittest.main()
