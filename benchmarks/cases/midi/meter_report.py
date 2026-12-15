"""Create a standalone Chinese meter report from distinct panel replays."""

import argparse
from collections import Counter, defaultdict
from html import escape
import json
from pathlib import Path
from statistics import mean

LABELS = {
    "transitions": "真实演奏变拍专项", "pianocore": "钢琴录音转写", "wjazzd": "爵士独奏转录",
    "all-asap": "全部开发作品", "legacy-validation": "原验证集（回归）",
    "legacy-performances": "演奏回归", "legacy-rhythm": "节奏回归",
    "asap": "ASAP 新增", "pop909": "POP909 编曲", "controls": "合成对照",
    "development": "开发与回归", "validation": "独立验证", "test": "留出验收",
}
METRICS = {"beat": "拍点", "downbeat": "小节线", "group": "分组", "meter": "整曲拍号",
           "opening": "首个强拍", "boundaries": "连续边界", "scale": "时值倍率达标",
           "changes": "变拍位置", "pickup": "弱起", "rhythm": "节奏", "pitch_rhythm": "音高与节奏",
           "exact": "完整节奏小节", "edits": "每百音修改", "score_midi": "乐谱 MIDI"}


def table(head, rows):
    def row(values, tag):
        return "<tr>" + "".join(f"<{tag}>{x}</{tag}>" for x in values) + "</tr>"
    return ('<div><table><thead>' + row(head, "th") + '</thead><tbody>'
            + "".join(row(r, "td") for r in rows) + "</tbody></table></div>")


def value(key, number):
    if number is None:
        return "—"
    if key == "edits":
        return f"{number:.1f}"
    if isinstance(number, bool):
        return "✓" if number else "×"
    return f"{number:.2%}"


def signatures(events):
    return " → ".join(escape(f"{n}/{d}") for _, n, d in events) or "—"


def coverage(cases):
    """Report per-meter support so one repeated performance cannot mask sparse coverage."""
    groups = defaultdict(lambda: defaultdict(list))
    for case in cases:
        if "scores" in case:
            changes = case["scores"]["reference_changes"]
            label = signatures(changes) if len(changes) == 1 else "变拍"
            groups[label][case["work"]].append(case["metrics"])
    if not groups:
        return ""
    rows = []
    for label, works in sorted(groups.items()):
        takes = [m for group in works.values() for m in group]
        values = [value(key, mean(mean(m[key] for m in group) for group in works.values()))
                  for key in ("meter", "beat", "downbeat", "opening")]
        rows.append([escape(label), len(works), len(takes), sum(m["meter"] for m in takes), *values])
    return ("<h3>可评拍号分布</h3>" + table(
        ["拍号", "作品组", "输入", "整曲命中数", "组均命中率", "拍点", "小节线", "首个强拍"], rows))


def section(report):
    out = [f'<h2>{LABELS[report["split"]]}</h2>']
    summaries = report["summary"]
    panels = sorted(summaries, key=lambda k: k != "all-asap")
    rows = []
    for key, label in METRICS.items():
        cells = []
        for name in panels:
            stat = summaries[name]["metrics"].get(key)
            cells.append("—" if not stat else
                         f'{value(key, stat["mean"])} <small>{stat["works"]} 组 · {stat["cases"]} 例</small>')
        if any(c != "—" for c in cells):
            rows.append([label, *cells])
    out.append(table(["指标", *(LABELS[k] for k in panels)],
                     [["清单", *(f'{summaries[k]["works"]} 组 · {summaries[k]["cases"]} 例' for k in panels)],
                      *rows]))
    cases = report["cases"]
    if report["split"] == "transitions":
        out.append("<p>钢琴变拍位置来自原谱与演奏起音的直接对齐，普通拍点可能含插值。"
                   "爵士组依据人工转录的独奏音符和逐拍标注，部分变拍处没有独奏起音。"
                   "按 70 毫秒容差汇总变拍事件，拍号序列另行评分。</p>")
        events = []
        for key in panels:
            scores = [r["scores"]["changes"] for r in cases if r["panel"] == key and "scores" in r]
            counts = [sum(v[field] for v in scores) for field in ("reference", "matched", "extra", "missed")]
            events.append([LABELS[key], len(scores), *counts])
        out.append(table(["来源", "有效输入", "参考变拍", "命中", "误报", "漏检"], events))
    out.append(coverage(cases))
    failures = Counter(msg for r in cases for k, msg in r.items() if k.endswith("failure"))
    out.append("<p>" + "　".join(f"{escape(k)} × {n}" for k, n in failures.items()) + "</p>")
    rows = []
    for case in cases:
        scores = case.get("scores", {})
        details = [escape(f"{k} · {v}") for k, v in case.items() if k.endswith("failure")]
        structure = scores.get("structure", {})
        error = structure.get("first_downbeat_error_seconds")
        rows.append([escape(case["source"]), signatures(scores.get("reference_changes", [])),
                     signatures(case.get("signatures", [])),
                     *(value(k, case.get("metrics", {}).get(k)) for k in ("beat", "downbeat", "group")),
                     "—" if error is None else f"{error*1000:+.0f}",
                     structure.get("bar_count_error", "—"), structure.get("longest_run", "—"),
                     value("rhythm", case.get("metrics", {}).get("rhythm")), "<br>".join(details)])
    out.append("<details><summary>逐例结果及未评分原因</summary>" + table(
        ["输入", "参考", "推断", "拍点", "小节线", "分组", "首拍差 ms", "完整小节数差", "最长连续小节", "节奏", "说明"],
        rows) + "</details>")
    return "".join(out)


def render(reports, label):
    """Keep splits separate and refuse to pool incompatible producer versions."""
    if not reports or len({r["split"] for r in reports}) != len(reports):
        raise ValueError("expected one report per split")
    if any(r[k] != reports[0][k] for r in reports for k in ("probe_sha256", "scorer_sha256")):
        raise ValueError("probe or scorer mismatch")
    identifiers = [row["work"] for doc in reports for row in doc["cases"]]
    if len(set(identifiers)) != sum(len({r["work"] for r in doc["cases"]}) for doc in reports):
        raise ValueError("work overlaps between splits")
    head = """<!DOCTYPE html><html lang="zh-CN"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1"><title>Ossia · 节拍评测</title>
<style>body{max-width:1200px;margin:auto;padding:3vw 4vw 6vw;background:#f7f8f5;color:#1b3031;
font:15px/1.65 system-ui,sans-serif;font-variant-numeric:tabular-nums}header{border-top:5px solid #156857;
padding-top:18px;color:#166455}h2{margin:38px 0 14px}div{overflow:auto;background:white}table{width:100%;
border-collapse:collapse;white-space:nowrap}td,th{text-align:right;padding:9px 14px;border-bottom:1px solid #e1e6e3}
td:first-child,th:first-child{text-align:left}th{background:#e2efea}small{display:block;color:#527370}
summary{cursor:pointer;color:#116a53;padding:10px 0}p{max-width:90ch}tr:hover{background:#ecf4f0}</style>
<header>OSSIA　/　节拍与记谱专项</header><h1>"""
    return head + escape(label) + """</h1>
<p>每部作品内先平均不同演奏，再按作品等权汇总。各列单独计分，开发集总计已经包含右侧的各组。合成对照按拍号序列分组。表中标出每项指标的实际覆盖。</p>
<p>拍点、小节线、变拍位置和分组使用 70 ms 容差的 F1。整曲拍号要求顺序正确且变拍时刻命中。首个强拍单独计分。连续边界要求一个小节两端都命中且中间没有额外小节线。时值倍率达标指完整小节总时值偏差不超过 10%。</p>
<p>POP909 只对照 MIDI 时间戳和第二列分组标记。合成样本检验受控条件。两者均不替代真人演奏的原谱还原度。缺少可评分参考时显示横线，错误逐例保留。</p>
<p>弱起比较书面长度，包含无弱起的作品。书面节奏、音高与节奏均按小节顺序计分。修改数是估算值。乐谱 MIDI 单列音高、起音和时值的 F1，允许一个源 tick 的结束误差。未执行谱面渲染和回放。</p>""" + "".join(
        section(report) for report in reports) + f'<p>推断程序 SHA-256　{escape(reports[0]["probe_sha256"])}</p></html>'


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reports", nargs="+", type=Path)
    parser.add_argument("--label", required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    html = render([json.loads(p.read_bytes()) for p in args.reports], args.label)
    with args.output.open("x", encoding="utf-8") as f:
        f.write(html)
