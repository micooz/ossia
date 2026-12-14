"""Build content-addressed, run-local assets for offline case inspection."""

import re
import subprocess
import tempfile
import wave
from base64 import b64encode
from hashlib import sha256
from pathlib import Path

from preview_media import engrave, pdf_pages, performance, waveform, xml_pages
from profiles import option
from samples import DATA, canonical, digest, load

FORMATS = {
    ".mid": "midi",
    ".midi": "midi",
    ".wav": "audio",
    ".pdf": "pdf",
    ".musicxml": "xml",
    ".xml": "xml",
    ".mxl": "xml",
    ".ly": "source",
    ".png": "image",
    ".jpg": "image",
    ".jpeg": "image",
}
REFERENCES = {
    "reference_visual": "参考谱",
    "musicxml": "参考谱",
    "score_midi": "参考 MIDI",
    "reference_midi": "参考 MIDI",
    "performance_reference": "参考演奏",
    "raw_score_midi": "原谱 MIDI",
}


def checked(path, checksum, base):
    if not path.resolve().is_relative_to(base.resolve()) or digest(path) != checksum:
        raise ValueError(f"preview artifact changed or outside root: {path.name}")
    return path


def source_path(directory, row):
    path = directory / "sources" / row["sha256"] / (row["converter"] + ".ly")
    return checked(path, row["source_sha256"], directory)


def verify_preview(root, snapshot):
    for name in snapshot.get("preview_files", []):
        if not re.fullmatch(r"[0-9a-f]{64}\.[a-z0-9]+", name):
            raise ValueError("invalid preview filename")
        checked(root / "preview" / name, name.split(".")[0], root)


class Preview:
    def __init__(self, root, context):
        self.root = root
        self.directory = root / "preview"
        self.directory.mkdir(exist_ok=True)
        if self.directory.is_symlink():
            raise ValueError("unexpected preview symlink")
        self.context = context
        self.files = set()
        self.cache = {}
        self.bank = None

    def store(self, data, suffix):
        name = sha256(data).hexdigest() + suffix
        if name not in self.files:
            path = self.directory / name
            if path.exists():
                checked(path, name.split(".")[0], self.root)
            else:
                with path.open("xb") as f:
                    f.write(data)
            self.files.add(name)
        return "preview/" + name

    def script(self, data):
        # Classic scripts work on file:// without a server or cross-origin fetch.
        return self.store(("document.currentScript.payload=" + canonical(data) + ";\n").encode(), ".js")

    def piano(self):
        if not self.bank:
            audio = Path(self.context["static"]) / "audio"
            bank = load(audio / "manifest.json")["instruments"]["piano"]
            self.bank = self.script(
                [
                    [sample["pitch"], b64encode((audio / sample["mp3"]).read_bytes()).decode("ascii")]
                    for sample in bank["samples"]
                ]
            )
        return self.bank

    def media(self, path, expected):
        ext = path.suffix.lower()
        key = expected, ext
        if key in self.cache:
            return self.cache[key]
        # Freeze input bytes even if the original dataset is later removed.
        content = path.read_bytes()
        if sha256(content).hexdigest() != expected:
            raise ValueError(f"preview input changed: {path.name}")
        url = self.store(content, ext)
        frozen = self.root / url
        item = {"kind": FORMATS[ext], "file": url, "sha256": expected}
        self.cache[key] = item
        try:
            if item["kind"] == "pdf":
                item["pages"] = [self.store(page, ".png") for page in pdf_pages(frozen)]
            elif item["kind"] == "xml":
                item["pages"] = [self.store(page, ".svg") for page in xml_pages(frozen)]
            elif item["kind"] == "image":
                item["pages"] = [url]
            elif item["kind"] == "source":
                item["data"] = self.script(content.decode("utf-8"))
            elif item["kind"] == "midi":
                notes, seconds = performance(frozen)
                item.update(data=self.script(notes), seconds=seconds)
                if any(not n[4] for n in notes):
                    try:
                        item["bank"] = self.piano()
                    except (OSError, KeyError):
                        item["playback_error"] = "缺少钢琴采样，无法试听"
            elif item["kind"] == "audio":
                peaks, seconds = waveform(frozen)
                item.update(data=self.script(peaks), seconds=seconds)
            if item.get("pages") == []:
                raise ValueError("没有可显示的页面")
        except (
            ValueError,
            RuntimeError,
            wave.Error,
            EOFError,
            ImportError,
            OSError,
            subprocess.SubprocessError,
        ) as exc:
            item["error"] = (
                str(exc) if isinstance(exc, ValueError) else "预览生成失败 · " + type(exc).__name__
            )
        return item

    def case(self, task, directory, row, definition, fixture=None):
        items = []
        issues = []

        def add(role, label, path, checksum, base):
            if not checksum:
                return
            checked(path, checksum, base)
            if path.suffix.lower() not in FORMATS:
                issues.append(label + "格式不支持预览")
                return
            if any(m["role"] == role and m["sha256"] == checksum for m in items):
                return
            media = self.media(path, checksum)
            if "playback_error" in media:
                issues.append(label + " · " + media["playback_error"])
            items.append(dict(media, role=role, label=label, name=path.name))

        if fixture:
            add("input", "输入谱", fixture, row["sha256"], fixture.parent)
            if row.get("source_sha256"):
                source = source_path(directory, row)
                add("output", "LilyPond 源码", source, row["source_sha256"], directory)
                with tempfile.TemporaryDirectory() as tmp:
                    folder = Path(tmp)
                    try:
                        engrave(self.root / items[-1]["file"], Path(self.context["engine"]), folder)
                    except (ValueError, OSError, subprocess.SubprocessError) as exc:
                        issues.append("转换源码排版失败 · " + type(exc).__name__)
                    else:
                        for label, ext in [("最终乐谱", ".pdf"), ("播放 MIDI", ".midi")]:
                            path = folder / ("score" + ext)
                            if path.is_file():
                                add("output", label, path, digest(path), folder)
                            else:
                                issues.append("没有生成" + label)
            else:
                issues.append("转换失败，未生成 LilyPond 源码")
        else:
            cmd = task["command"]
            images = task["kind"] == "omr"
            base = Path(option(cmd, "--data" if images else "--data-dir", DATA))
            files = definition.get("files") or {
                k: f"score-images/collabscore/{row['id']}.{k}" for k in ("jpg", "musicxml")
            }
            hashes = row["input_sha256"]
            case = directory / row["id"]
            if not case.resolve().is_relative_to(directory.resolve()):
                raise ValueError("invalid case directory")
            for key in ["jpg" if images else "input", *REFERENCES]:
                if key not in files:
                    continue
                path = base / (files[key] if images else files[key]["path"])
                is_ref = key in REFERENCES
                add(
                    "reference" if is_ref else "input",
                    REFERENCES.get(key, "原始输入"),
                    path,
                    hashes[key],
                    base,
                )
            if images:
                variants = {
                    "resize-2x": "input-resize-2x.png",
                    "low-resolution": "input-low-resolution.jpg",
                    "pdf-two-page": "input-two-page.pdf",
                    "pdf": "input.pdf",
                }
                if row.get("enhanced_input_sha256"):
                    add("input", "模型输入", case / "input-enhanced.png", row["enhanced_input_sha256"], case)
                elif row.get("derived_input_sha256") and row["derived_input_sha256"] != hashes["jpg"]:
                    add(
                        "input",
                        "模型输入",
                        case / variants[row["input_mode"]],
                        row.get("derived_input_sha256"),
                        case,
                    )
                if "score_midi" not in hashes:
                    expected = (
                        row.get("playback", {}).get("reference_preparation", {}).get("reference_midi_sha256")
                    )
                    add("reference", "参考 MIDI", case / "reference-page.midi", expected, case)
                add(
                    "intermediate", "识别谱", case / "recognized.musicxml", row.get("recognized_sha256"), case
                )
                for fmt, name, label in [
                    ("pdf", "score.pdf", "最终乐谱"),
                    ("midi", "playback.mid", "播放 MIDI"),
                    ("ly", "score.ly", "LilyPond 源码"),
                    ("musicxml", "final.musicxml", "导出 MusicXML"),
                ]:
                    add("output", label, case / name, row.get("exports", {}).get(fmt, {}).get("sha256"), case)
            else:
                for role, name, label in [
                    ("input", "low-rate.wav", "模型输入"),
                    ("intermediate", "transcription.mid", "转写 MIDI"),
                    ("output", "output.pdf", "最终乐谱"),
                    ("output", "output.mid", "播放 MIDI"),
                    ("output", "output.ly", "LilyPond 源码"),
                    ("output", "output.musicxml", "导出 MusicXML"),
                ]:
                    add(role, label, case / name, row.get("artifact_sha256", {}).get(name), case)
        if not any(m["role"] == "output" for m in items):
            issues.append("本次没有输出文件")
        return {"media": items, "issues": issues}
