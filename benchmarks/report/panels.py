"""Curated benchmark comparisons and the fields that feed them."""

from collections import defaultdict
from dataclasses import dataclass
import json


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
        return 2 * audit[match] / total if total else None
    return score


OK = ("完成", lambda case: case.get("status") == "ok")
SCORE_MIDI = (
    ("起音 F1", field("metrics.onset.f1")),
    ("起音＋时值 F1", field("metrics.onset_and_duration.f1")),
    ("起音＋时值 F1（严格）", field("metrics.onset_and_duration_strict.f1")),
)
SCORE_AUDIO = (
    ("转写 · 起音 F1", field("transcription_metrics.onset.f1")),
    ("转写 · 原始 note-off F1", field("transcription_metrics.onset_and_duration.f1")),
    ("播放 · 起音 F1", field("playback_performance_metrics.onset.f1")),
    ("播放 · 原始 note-off F1", field("playback_performance_metrics.onset_and_duration.f1")),
)


def exported(fmt):
    return lambda case: bool(case.get("exports", {}).get(fmt, {}).get("sha256"))


OMR_COVERAGE = (
    ("创建谱面", lambda c: bool(c.get("document_created"))),
    ("PDF", exported("pdf")),
    ("MIDI", exported("midi")),
    ("重导出 MusicXML", exported("musicxml")),
    ("编辑验证", lambda c: bool(c.get("edit_source_roundtrip"))),
    ("往返一致", lambda c: c["roundtrip"]["status"] == "ok" if "roundtrip" in c else None),
    ("全流程通过", lambda c: c["status"] == "ok" if "roundtrip" in c else None),
)


def converter_panels(load, kind, select=lambda _: True):
    source = f"cases/{kind}/report/converter-routes.json"
    try:
        records = runs(load, source)
    except (FileNotFoundError, KeyError):
        return []
    groups = defaultdict(dict)
    for run in records:
        name, separator, converter = run['label'].rpartition('|')
        if not separator or converter not in ('lilypond', 'ossia') or converter in groups[name]:
            raise ValueError('invalid converter comparison labels')
        actual = run.get('provenance', {}).get('converter') if kind == 'omr' else run.get('musicxml_converter')
        if actual != converter:
            raise ValueError(f'converter provenance does not match label: {run["label"]}')
        if kind != 'omr' and any(
            case.get('musicxmlConverter') != converter or
            (case.get('status') == 'ok' and case.get('report', {}).get('musicxmlConverter') != converter)
            for case in run['cases']
        ):
            raise ValueError(f'case converter provenance does not match label: {run["label"]}')
        groups[name][converter] = run['cases']
    result = []
    for name, rows in groups.items():
        if set(rows) != {'lilypond', 'ossia'}:
            raise ValueError(f'incomplete converter pair: {name}')
        if not select(name):
            continue
        if kind == 'omr':
            def key(case):
                pair = omr_key(case)
                recognition = case.get('recognized_sha256')
                return (*pair, recognition) if pair and recognition else None
            coverage = OMR_COVERAGE
            scores = (("播放 · 起音 F1", field('playback.metrics.onset.f1')),
                      ("播放 · 起音＋时值 F1", field('playback.metrics.onset_and_duration.f1')))
            note = '评分只配对识谱 MusicXML 哈希一致的样本；失败仍计入完成率。'
        else:
            reference = 'performance_reference' if kind == 'audio' else 'reference_midi'
            def key(case, reference=reference, kind=kind):
                pair = sample_key(reference)(case)
                options = case.get('midiNotation')
                if not pair or not options:
                    return None
                result = (*pair, json.dumps(options, sort_keys=True),
                          json.dumps(case.get('audioOptions'), sort_keys=True))
                if kind == 'audio':
                    transcription = case.get('exports_sha256', {}).get('transcription.mid')
                    return (*result, transcription) if transcription else None
                return result
            coverage = (OK,)
            scores = SCORE_AUDIO if kind == 'audio' else SCORE_MIDI
            note = ('评分只配对转写 MIDI 哈希一致的样本；失败仍计入完成率。' if kind == 'audio'
                    else '相同输入、参考和记谱选项的端到端比较；中间记谱结果未单独核验。')
        result.append(Panel(f'转换器对照 · {name}', (source,),
                            {'LilyPond': rows['lilypond'], 'Ossia': rows['ossia']},
                            key, coverage, scores, note))
    return result


def omr(load):
    coverage = OMR_COVERAGE + (
        ("识别可评分", lambda c: field("metrics.recognition.status")(c) == "ok"),
    )
    scores = (
        ("播放 · 起音 F1", field("playback.metrics.onset.f1")),
        ("播放 · 起音＋时值 F1", field("playback.metrics.onset_and_duration.f1")),
    )
    original = "cases/omr/report/collabscore-routes.json"
    resize = "cases/omr/report/resize-2x-comparison.json"
    openscore = "cases/omr/openscore/report/openscore-pages.json"
    panels = [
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
    for source, title, note in (
        ("cases/omr/report/synthetic.json", "原创合成谱面 · 配对变体",
         "同一批原创谱面的原图和模糊图；不代表真实扫描或复杂谱面的整体质量。"),
        ("cases/omr/report/real.json", "Debussy 手稿 · 探索样本",
         "模型训练重叠未知，参考未人工核对；失败和无法评分的样本保留在分母中。"),
    ):
        try:
            records = runs(load, source)
        except (FileNotFoundError, KeyError):
            continue
        def key(case):
            hashes = case.get("input_sha256") or {}
            return (case.get("id"), hashes.get("musicxml")) if case.get("id") and hashes.get("musicxml") else None
        panels.append(Panel(title, (source,), by_run(records), key, coverage,
                            (("识别 · 音高起音时值 F1", field("metrics.recognition_structure.pitch_onset_duration.f1")),
                             *scores), note))
    panels.extend(converter_panels(load, 'omr'))
    return panels


def midi(load):
    baseline = "cases/midi/report/notation-corpus.json"
    expanded = "cases/midi/report/urmp-performance.json"
    piano = "cases/midi/report/piano-performances.json"
    cases = [c for run in runs(load, baseline) for c in run["cases"]]
    try:
        piano_summary = load(piano)
    except KeyError:
        piano = baseline
        piano_cases = [c for c in cases if c["group"] == "human-performance"]
    else:
        piano_cases = [c for run in piano_summary["runs"] for c in run["cases"]]
    key = sample_key("reference_midi")
    panels = [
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
    source = "cases/midi/report/synthetic.json"
    try:
        synthetic = runs(load, source)
    except (FileNotFoundError, KeyError):
        synthetic = []
    if synthetic:
        panels.append(Panel("原创合成谱面 MIDI", (source,), by_run(synthetic), key, (OK,), SCORE_MIDI,
                            "原创谱面生成的 MIDI；检查转换与播放保留，不代表真人演奏记谱质量。"))
    panels.extend(converter_panels(load, 'midi'))
    return panels


def musicxml(load):
    source = "cases/musicxml/report/converter-fixtures.json"
    panels = [Panel("相同 MusicXML 测试谱", (source,),
                  group(load(source)["cases"], lambda c: c["converter"]),
                  field("sha256"),
                  (("转换成功", lambda c: c.get("convert_exit") == 0),
                  ("探针执行成功", lambda c: c.get("probe_exit") == 0),
                  ("内容检查通过", field("check_passed"))),
                  (("起音 F1", xml_note_f1("onset_match")),
                   ("起音＋时值 F1", xml_note_f1("duration_and_onset_match"))),
                  "F1 根据参考谱和转换后谱面的音符匹配情况计算。")]
    complex_source = 'cases/musicxml/report/complex-time.json'
    try:
        cases = load(complex_source)['cases']
    except (FileNotFoundError, KeyError):
        return panels
    panels.append(Panel('手稿识别复杂时值 · 简化样本', (complex_source,),
                        group(cases, lambda c: c['converter']), field('sha256'),
                        (("转换成功", lambda c: c.get('convert_exit') == 0),
                         ("探针执行成功", lambda c: c.get('probe_exit') == 0),
                         ("内容检查通过", field("check_passed"))), (),
                        '检查手稿简化样本中的 forward 时值是否保留。探针执行成功仍可能丢失时值。'))
    return panels


def piano(load):
    source = "cases/audio/mobimml-piano/report/maestro-performances.json"
    panels = [Panel("MAESTRO 钢琴录音", (source,),
                  group(explicit_notation(c for run in runs(load, source) for c in run["cases"]), notation),
                  sample_key("performance_reference"), (OK,), SCORE_AUDIO,
                  "所有路线先使用 MobiMML Piano 将录音转成 MIDI，再分别用 MIDI 网格、DuET 或 Beat This! 记谱。"
                  "Beat This! 使用原始录音估计节拍。原始 note-off 时值未统一踏板语义。")]
    synthetic_source = "cases/audio/mobimml-piano/report/synthetic.json"
    try:
        cases = [c for run in runs(load, synthetic_source) for c in run["cases"]]
    except (FileNotFoundError, KeyError):
        cases = []
    def variant(case):
        return "加噪" if case["id"].endswith("-audio-noise.wav") else "干净"
    def paired(case):
        identity = case["id"].removesuffix("-audio-noise.wav").removesuffix("-audio.wav")
        reference = case.get("files", {}).get("performance_reference", {}).get("sha256")
        return (identity, reference) if reference else None
    paired_cases = [case for case in cases if case["id"].endswith(("-audio.wav", "-audio-noise.wav"))]
    if paired_cases:
        panels.append(Panel("原创合成 · 钢琴采样", (synthetic_source,), group(paired_cases, variant), paired,
                        (OK,), SCORE_AUDIO, "同一 MIDI 使用钢琴采样合成，干净和加噪配对；不是真人演奏。"))
    for suffix, label in (("-audio-crop.wav", "裁剪"), ("-audio-splice.wav", "拼接")):
        selected = [case for case in cases if case["id"].endswith(suffix)]
        if selected:
            panels.append(Panel(f"原创合成 · 钢琴采样{label}", (synthetic_source,), {label: selected},
                                sample_key("performance_reference"), (OK,), SCORE_AUDIO,
                                "参考音符已随音频裁剪或拼接同步调整；不直接与完整音频分数配对。"))
    real_source = "cases/audio/mobimml-piano/report/real.json"
    try:
        real_runs = runs(load, real_source)
    except (FileNotFoundError, KeyError):
        real_runs = []
    for run in real_runs:
        panels.append(Panel(f"真实录音 · {run['label']}", (real_source,), {run["label"]: run["cases"]},
                            sample_key("performance_reference"), (OK,), (
                                ("转写 · 起音 F1", field("transcription_metrics.onset.f1")),
                                ("转写 · 按键参考时值 F1", field("transcription_metrics.onset_and_duration.f1")),
                                ("播放 · 起音 F1", field("playback_performance_metrics.onset.f1")),
                                ("播放 · 按键参考时值 F1", field("playback_performance_metrics.onset_and_duration.f1")),
                                ("转写 · 参考踏板延长 F1", field("transcription_pedal_metrics.reference_pedal_output_raw.onset_and_duration.f1")),
                                ("转写 · 作者发声标签 F1", field("author_frame_metrics.author_frame_output_raw.onset_and_duration.f1")),
                                ("播放 · 双方踏板延长 F1", field("playback_pedal_metrics.both_pedal_extended.onset_and_duration.f1"))),
                            "按键时值使用 MIDI note-off；踏板时值及 PianoVAM 作者发声标签均由 MIDI 踏板推导，非实测声学终点。训练重叠未知。"))
    panels.extend(converter_panels(load, 'audio', lambda name: name.startswith('piano-')))
    return panels


def muscriptor(load):
    guitar = "cases/audio/muscriptor/report/guitarset.json"
    expanded = "cases/audio/muscriptor/report/urmp-performances.json"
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
    source = "cases/audio/muscriptor/report/synthetic-instruments.json"
    try:
        synthetic = runs(load, source)
    except (FileNotFoundError, KeyError):
        synthetic = []
    for run in synthetic:
        panels.append(Panel(f"原创合成 · {run['label']}", (source,), {run["label"]: run["cases"]},
                            sample_key("performance_reference"), (OK,), SCORE_AUDIO,
                            "指定乐器采样合成；训练重叠与真实演奏表现不能由此推断。"))
    panels.extend(converter_panels(load, 'audio', lambda name: not name.startswith('piano-')))
    return panels


SECTIONS = (
    ("omr", "图片转谱", omr),
    ("midi", "MIDI 转谱", midi),
    ("musicxml", "MusicXML 转谱", musicxml),
    ("piano", "钢琴录音转谱", piano),
    ("muscriptor", "多乐器录音转谱", muscriptor),
)
