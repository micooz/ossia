"""Create reproducible scan variants for product import checks."""

import io
from pathlib import Path

from PIL import Image


def image_pdf(jpeg, pages):
    with Image.open(io.BytesIO(jpeg)) as image:
        if image.format != "JPEG" or image.mode not in ("RGB", "L"):
            raise ValueError("PDF fixture requires an RGB or grayscale JPEG")
        width, height = image.size
        color_space = "DeviceGray" if image.mode == "L" else "DeviceRGB"
    w, h = width * 72 / 150, height * 72 / 150
    page_ids = [4 + 2 * i for i in range(pages)]
    objects = [b"<< /Type /Catalog /Pages 2 0 R >>",
               f"<< /Type /Pages /Count {pages} /Kids [{' '.join(f'{p} 0 R' for p in page_ids)}] >>".encode(),
               f"<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /{color_space} /BitsPerComponent 8 /Filter /DCTDecode /Length {len(jpeg)} >>\nstream\n".encode() + jpeg + b"\nendstream"]
    for page_id in page_ids:
        content = f"q {w:.4f} 0 0 {h:.4f} 0 0 cm /Im0 Do Q\n".encode()
        objects.append(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.4f} {h:.4f}] /Resources << /XObject << /Im0 3 0 R >> >> /Contents {page_id + 1} 0 R >>".encode())
        objects.append(f"<< /Length {len(content)} >>\nstream\n".encode() + content + b"endstream")
    output = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for index, obj in enumerate(objects, 1):
        offsets.append(len(output))
        output.extend(f"{index} 0 obj\n".encode() + obj + b"\nendobj\n")
    xref = len(output)
    output.extend(f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode())
    for offset in offsets:
        output.extend(f"{offset:010d} 00000 n \n".encode())
    output.extend(f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode())
    return bytes(output)


def derive(source: Path, mode: str, directory: Path) -> Path:
    if mode == "original":
        return source
    if mode == "low-resolution":
        target = directory / "input-low-resolution.jpg"
        with Image.open(source) as image:
            width, height = image.size
            image.convert("RGB").resize((max(1, width * 2 // 5), max(1, height * 2 // 5)),
                                        Image.Resampling.LANCZOS).save(target, "JPEG", quality=65, optimize=False)
        return target
    if mode == "resize-2x":
        target = directory / "input-resize-2x.png"
        with Image.open(source) as image:
            width, height = image.size
            image.convert("RGB").resize((width * 2, height * 2), Image.Resampling.LANCZOS).save(target)
        return target
    target = directory / ("input-two-page.pdf" if mode == "pdf-two-page" else "input.pdf")
    target.write_bytes(image_pdf(source.read_bytes(), 2 if mode == "pdf-two-page" else 1))
    return target
