#!/usr/bin/env python3
"""Build the offline benchmark report from curated JSON summaries."""

import argparse
import datetime
import json
import os
from html import escape
from pathlib import Path
from statistics import mean
from urllib.parse import quote

from history import archived_runs, read_summaries, save_run
from panels import SECTIONS

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def bar(value, label, *, kind):
    """Render a bar on a fixed 0–100% scale, with a readable value."""
    if value is None:
        return f'<span class="missing">{escape(label)}</span>'
    if not 0 <= value <= 1:
        raise ValueError(f"Metric out of range: {value}")
    return (
        f'<span class="number">{escape(label)}</span>'
        f'<span class="track {kind}" aria-hidden="true">'
        f'<span style="width:{value * 100:.6f}%"></span></span>'
    )


def paired_scores(rows, key, metric):
    """Show quality on the same scoreable samples for every scored row."""
    observations = []
    for cases in rows.values():
        scores = {}
        count = 0
        for case in cases:
            value = metric(case)
            if value is None:
                continue
            count += 1
            sample = key(case)
            if sample is None:
                continue
            if sample in scores:
                raise ValueError("Duplicate scored sample in a comparison row")
            scores[sample] = value
        observations.append((scores, count))

    active = [set(scores) for scores, count in observations if count]
    common = set.intersection(*active) if active else set()
    for scores, count in observations:
        if not common or not count:
            yield None, count, 0
        else:
            yield mean(scores[sample] for sample in sorted(common)), count, len(common)


def render_panel(panel, anchor, output_dir, summary_root):
    columns = [label for label, _ in (*panel.coverage, *panel.scores)]
    heading = []
    for label in columns:
        help_text = ""
        if label == "起音＋时值 F1（严格）":
            help_text = (
                '<details class="metric-help"><summary aria-label="严格评分的说明">'
                '<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" '
                'stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">'
                '<circle cx="12" cy="12" r="10"/><path d="M9.5 9a2.5 2.5 0 1 1 4 2c-.9.6-1.5 1-1.5 2.2"/>'
                '<circle cx="12" cy="16.7" r=".8" fill="currentColor" stroke="none"/></svg></summary>'
                '<span>严格评分允许的起音误差为四分音符时长的 1/32，普通评分为 1/8。'
                '时值误差不得超过上述对应容差或参考时值的 20%，取较大值。</span></details>'
            )
        heading.append(f'<th scope="col">{escape(label)} {help_text}</th>')
    rows = dict(sorted(panel.rows.items(), key=lambda item: item[0].casefold()))
    scores = [list(paired_scores(rows, panel.key, metric)) for _, metric in panel.scores]
    table_rows = []
    for index, (label, cases) in enumerate(rows.items()):
        coverage_cells = []
        for _, metric in panel.coverage:
            values = [metric(case) for case in cases]
            if None in values:
                coverage_cells.append(bar(None, "未测", kind="coverage"))
                continue
            count = sum(map(bool, values))
            coverage_cells.append(bar(count / len(cases) if cases else None,
                                      f"{count}/{len(cases)}" if cases else "无样本", kind="coverage"))

        score_cells = []
        for column in scores:
            value, available, shared = column[index]
            if value is None:
                label_text = "无共同评分" if available else "未评分"
            else:
                label_text = f"{value:.1%}"
            score_cells.append(
                bar(value, label_text, kind="quality")
                + f'<small>共同 {shared} · 有分 {available}/{len(cases)}</small>'
            )
        cells = "".join(f"<td>{content}</td>" for content in coverage_cells + score_cells)
        table_rows.append(f'<tr><th scope="row">{escape(label)}</th>{cells}</tr>')

    links = []
    for source in panel.sources:
        href = quote(os.path.relpath(summary_root / source, output_dir))
        links.append(f'<a href="{escape(href)}">{escape(Path(source).name)}</a>')
    return (
        f'<figure><div class="figure-header"><h3 id="{anchor}">{escape(panel.title)}</h3>'
        f'<span class="current-source">{"、".join(links)}</span></div>'
        f'<div class="chart" role="region" aria-labelledby="{anchor}" tabindex="0">'
        f'<table data-panel="{anchor}" data-coverage="{len(panel.coverage)}">'
        f'<thead><tr><th scope="col">路线</th>{"".join(heading)}</tr></thead>'
        f'<tbody>{"".join(table_rows)}</tbody></table></div>'
        f'<figcaption>{escape(panel.note)}</figcaption>'
        '</figure>'
    )


def build(output_dir, summary_root, summaries, runs, run_status=None):
    nav = []
    sections = []
    for anchor, title, get_panels in SECTIONS:
        nav.append(f'<a href="#{anchor}">{escape(title)}</a>')
        charts = "".join(render_panel(panel, f"{anchor}-{i}", output_dir, summary_root)
                         for i, panel in enumerate(get_panels(summaries.__getitem__), 1))
        note = ""
        if anchor == "omr":
            note = ("<p>各阶段均以全部输入为分母。全流程要求建谱、导出、编辑验证与往返检查全部通过。"
                    "往返用 LilyPond 回读导出的 MusicXML，核对合并延音后的音高、起音、时值、"
                    "播放 MIDI、小节和拍号、圆滑线端点。参考谱 F1 单独评价识别质量。"
                    "旧报告缺少的检查标为“未测”。</p>")
        sections.append(f'<section id="{anchor}"><h2>{escape(title)}</h2>{note}{charts}</section>')

    template = (HERE / "template.html").read_text(encoding="utf-8")
    payload = json.dumps(runs, ensure_ascii=False, allow_nan=False).replace("<", "\\u003c")
    return (template.replace("/* DASHBOARD_STYLE */", (HERE / "style.css").read_text(encoding="utf-8"))
            .replace("<!-- RUN_STATUS -->", (
                f'<p>本报告使用本次评测的汇总；<a href="{escape(quote(run_status))}">查看执行范围和状态</a>。</p>'
                if run_status else '<p>本报告读取所选汇总文件；各项可能来自不同运行，请查看来源后比较。</p>'))
            .replace("<!-- NAVIGATION -->", "".join(nav))
            .replace("<!-- CHARTS -->", "".join(sections))
            .replace("<!-- GENERATED -->", datetime.datetime.now().astimezone().date().isoformat())
            .replace("/* COMPARE_SCRIPT */", (HERE / "compare.js").read_text(encoding="utf-8"))
            .replace("<!-- ARCHIVED_RUNS -->", payload))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT / ".bench" / "public" / "report.html")
    parser.add_argument("--summary-root", type=Path, default=ROOT / ".bench" / "public" / "summaries",
                        help="Read local case summaries (default: .bench/public/summaries/)")
    parser.add_argument("--runs-dir", type=Path, default=ROOT / ".bench" / "public" / "report" / "runs",
                        help="Directory of saved benchmark snapshots")
    parser.add_argument("--save-run", metavar="NAME",
                        help="Archive the complete dashboard summaries under a new name")
    parser.add_argument("--run-status", help="Relative path to the suite execution status")
    args = parser.parse_args()
    output = args.output.resolve()
    summary_root = args.summary_root.resolve()
    try:
        summaries = read_summaries(summary_root)
    except FileNotFoundError as error:
        parser.error(f"Missing local summary {error.filename}. Generate the required summaries "
                     "or pass --summary-root with a complete set.")
    if args.save_run:
        print(save_run(args.runs_dir, args.save_run, summaries))
    html = build(output.parent, summary_root, summaries, archived_runs(args.runs_dir), args.run_status)
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(html, encoding="utf-8")
    print(output)


if __name__ == "__main__":
    main()
