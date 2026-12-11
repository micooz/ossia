"""Curated benchmark comparisons and the fields that feed them."""

from collections import defaultdict
from dataclasses import dataclass


@dataclass
class Panel:
    title: str
    sources: tuple
    rows: dict
    key: object
    coverage: tuple
    scores: tuple
    note: str


def field(path):
    """Read one named metric from either a case or nested metrics."""
    def read(row):
        for part in path.split("."):
            if not isinstance(row, dict):
                return None
            row = row.get(part)
        return row
    return read


def sample_key(reference):
    def key(case):
        hashes = case.get("input_sha256") or {}
        files = case.get("files", {})
        parts = tuple(hashes.get(part) or files.get(part, {}).get("sha256")
                      for part in ("input", reference))
        return parts if all(parts) else None
    return key


def runs(load, source):
    return load(source)["runs"]


def by_run(records, predicate=lambda _: True):
    return {run["label"]: [case for case in run["cases"] if predicate(case)]
            for run in records}


def group(cases, variant):
    rows = defaultdict(list)
    for case in cases:
        rows[variant(case)].append(case)
    return dict(rows)


def notation(case):
    requested = case["midiNotation"]
    if requested["engine"] == "duet":
        return "DuET"
    return {"midi": "MIDI 网格", "beat-this": "Beat This!",
            "auto": "自动选拍"}.get(requested.get("beatSource"), requested["engine"])


def explicit_notation(cases):
    return (case for case in cases if case.get("midiNotation", {}).get("beatSource") != "auto")


def omr_key(case):
    hashes = case.get("input_sha256") or {}
    # Pair by original page and reference. An input variant may resize that page.
    return (hashes["jpg"], hashes["musicxml"]) if hashes.get("jpg") and hashes.get("musicxml") else None


def xml_note_f1(match):
    def score(row):
        audit = row.get("audit")
        if not audit:
            return None
        total = audit["source_notes"] + audit["dest_notes"]
        return 2 * audit[match] / total if total else 1
    return score


OK = ("完成", lambda case: case.get("status") == "ok")
SCORE_MIDI = (
    ("起音 F1", field("metrics.onset.f1")),
    ("起音＋时值 F1", field("metrics.onset_and_duration.f1")),
    ("起音＋时值 F1（严格）", field("metrics.onset_and_duration_strict.f1")),
)
SCORE_AUDIO = (
    ("转写 · 起音 F1", field("transcription_metrics.onset.f1")),
    ("转写 · 起音＋时值 F1", field("transcription_metrics.onset_and_duration.f1")),
    ("播放 · 起音 F1", field("playback_performance_metrics.onset.f1")),
    ("播放 · 起音＋时值 F1", field("playback_performance_metrics.onset_and_duration.f1")),
)


def omr(load):
    coverage = (
        ("创建谱面", field("document_created")),
        ("重导出 MusicXML", lambda c: bool(field("exports.musicxml.sha256")(c))),
        ("声部和小节可评分", lambda c: field("metrics.recognition.status")(c) == "ok"),
    )
    scores = (
        ("播放 · 起音 F1", field("playback.metrics.onset.f1")),
        ("播放 · 起音＋时值 F1", field("playback.metrics.onset_and_duration.f1")),
    )
    original = "omr/report/collabscore-routes.json"
    resize = "omr/report/resize-2x-comparison.json"
    openscore = "omr/openscore/report/openscore-pages.json"
    return [
        Panel("CollabScore 扫描 · 原尺寸", (original,),
              {label.removesuffix("-original"): cases for label, cases in by_run(runs(load, original)).items()
               if label.endswith("-original")}, omr_key, coverage, scores,
              "同一组真实扫描页。"),
        Panel("CollabScore 扫描 · 2× 放大", (resize,), by_run(runs(load, resize)),
              omr_key, coverage, scores, "三种服务使用同一批放大图。"),
        Panel("OpenScore · 数字渲染页面", (openscore,), by_run(runs(load, openscore)),
              omr_key, coverage, scores,
              "输入是电脑排版的乐谱图片。Audiveris 2× 使用同一批页面的放大版本。"),
    ]


def midi(load):
    baseline = "midi/report/notation-corpus.json"
    expanded = "midi/report/urmp-performance.json"
    piano = "midi/report/piano-performances.json"
    cases = [c for run in runs(load, baseline) for c in run["cases"]]
    try:
        piano_summary = load(piano)
    except KeyError:
        piano = baseline
        piano_cases = [c for c in cases if c["group"] == "human-performance"]
    else:
        piano_cases = [c for run in piano_summary["runs"] for c in run["cases"]]
    key = sample_key("reference_midi")
    return [
        Panel("谱面生成的 MIDI", (baseline,),
              group(explicit_notation(c for c in cases if c["group"] == "score-generated"), notation),
              key, (OK,), SCORE_MIDI, "检查 MIDI 转换是否保留书写时值。"),
        Panel("ASAP 钢琴演奏", (piano,),
              group(explicit_notation(piano_cases), notation),
              key, (OK,), SCORE_MIDI,
              "三条路线比较同一批演奏；含既有样本和新增样本。按参考谱绝对拍位评分，不自动调整起点或节拍倍率。"),
        Panel("URMP 乐器演奏", (expanded,),
              group(explicit_notation(c for run in runs(load, expanded) for c in run["cases"]), notation),
              key, (OK,), SCORE_MIDI, "演奏与参考谱的时间对齐尚未独立核验。"),
    ]


def musicxml(load):
    source = "musicxml/report/converter-fixtures.json"
    return [Panel("相同 MusicXML 测试谱", (source,),
                  group(load(source)["cases"], lambda c: c["converter"]),
                  field("sha256"),
                  (("转换成功", lambda c: c.get("convert_exit") == 0),
                  ("音符检查成功", lambda c: c.get("probe_exit") == 0)),
                  (("起音 F1", xml_note_f1("onset_match")),
                   ("起音＋时值 F1", xml_note_f1("duration_and_onset_match"))),
                  "F1 根据参考谱和转换后谱面的音符匹配情况计算。")]


def piano(load):
    source = "audio/mobimml-piano/report/maestro-performances.json"
    return [Panel("MAESTRO 钢琴录音", (source,),
                  group(explicit_notation(c for run in runs(load, source) for c in run["cases"]), notation),
                  sample_key("performance_reference"), (OK,), SCORE_AUDIO,
                  "所有路线先使用 MobiMML Piano 将录音转成 MIDI，再分别用 MIDI 网格、DuET 或 Beat This! 记谱。"
                  "Beat This! 使用原始录音估计节拍。转写和播放均按实际演奏时间评分。")]


def muscriptor(load):
    guitar = "audio/muscriptor/report/guitarset.json"
    expanded = "audio/muscriptor/report/urmp-performances.json"
    variants = {"small-conditioned": "Small · 指定吉他",
                "small-unconditioned": "Small · 无乐器约束",
                "medium-fp16": "Medium FP16", "medium-fp8": "Medium FP8"}
    panels = []
    for style, title in (("solo", "GuitarSet · 独奏"), ("comp", "GuitarSet · 伴奏")):
        rows = by_run(runs(load, guitar), lambda c: c.get("playing_style") == style)
        panels.append(Panel(title, (guitar,), {variants.get(k, k): v for k, v in rows.items()},
                            sample_key("performance_reference"), (OK,), SCORE_AUDIO,
                            "各路线使用 MuScriptor 的 Small 或 Medium 型号转写，再用 MIDI 网格记谱。"
                            "指定吉他表示转写时限定乐器；按演奏时间与音符标注比较。"))
    urmp_names = {"small-fp32": "Small FP32", "small-fp32-beat": "Small FP32 · Beat",
                  "medium-fp16": "Medium FP16", "medium-fp16-beat": "Medium FP16 · Beat",
                  "medium-fp8": "Medium FP8", "medium-fp8-beat": "Medium FP8 · Beat"}
    urmp_rows = by_run(runs(load, expanded))
    panels.append(Panel("URMP · 长笛、小提琴、大提琴", (expanded,),
                        {urmp_names.get(key, key): value for key, value in urmp_rows.items()},
                        sample_key("performance_reference"),
                        (OK,), SCORE_AUDIO,
                        "各路线使用 MuScriptor 的 Small 或 Medium 型号转写。"
                        "带 Beat 的路线使用 Beat This! 根据原始录音估拍，其余使用 MIDI 网格。"
                        "转写和播放均按实际演奏时间评分。"))
    return panels


SECTIONS = (
    ("omr", "图片转谱", omr),
    ("midi", "MIDI 转谱", midi),
    ("musicxml", "MusicXML 转谱", musicxml),
    ("piano", "钢琴录音转谱", piano),
    ("muscriptor", "多乐器录音转谱", muscriptor),
)
