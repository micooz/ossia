'use strict';

function sameCoverageCohort(before, after) {
  function keys(cases) {
    return cases.map(
      (sample) => sample.key && JSON.stringify([sample.key, sample.recognitionScorer]),
    );
  }
  const left = keys(before);
  const right = new Set(keys(after));
  return (
    left.length > 0 &&
    left.length === after.length &&
    right.size === left.length &&
    new Set(left).size === left.length &&
    left.every((key) => key !== null && right.has(key))
  );
}

function scoreComparison(before, after, index) {
  function collect(cases) {
    const values = [];
    const paired = new Map();
    for (const sample of cases) {
      const value = sample.scores[index];
      if (!Number.isFinite(value)) continue;
      values.push(value);
      if (sample.key === null || sample.scorer === null) continue;
      const key = JSON.stringify([sample.key, sample.scorer]);
      if (paired.has(key)) {
        paired.set(key, null);
      } else {
        paired.set(key, value);
      }
    }
    return { values, paired };
  }

  const old = collect(before);
  const next = collect(after);
  const common = [...old.paired.keys()].filter(
    (key) => old.paired.get(key) !== null && Number.isFinite(next.paired.get(key)),
  );
  const mean = (values) =>
    values.length ? values.reduce((sum, n) => sum + n, 0) / values.length : null;
  const left = common.length ? mean(common.map((key) => old.paired.get(key))) : mean(old.values);
  const right = common.length ? mean(common.map((key) => next.paired.get(key))) : mean(next.values);
  return { left, right, common: common.length, counts: [old.values.length, next.values.length] };
}

function compareCell(cell, left, right, labels, delta, detail) {
  for (const [i, value] of [left, right].entries()) {
    const line = document.createElement('div');
    line.className = i === 0 ? 'compare-value before' : 'compare-value after';
    line.textContent = `${i === 0 ? 'A' : 'B'} ${labels[i]}`;
    if (value !== null) {
      const track = document.createElement('span');
      track.className = 'track';
      track.setAttribute('aria-hidden', 'true');
      const bar = document.createElement('span');
      bar.style.width = `${value * 100}%`;
      track.append(bar);
      line.append(track);
    }
    cell.append(line);
  }

  const change = document.createElement('strong');
  if (delta === null) {
    change.textContent = '无法计算差值';
    change.className = 'delta muted';
  } else {
    const points = Math.round(delta * 1000) / 10;
    change.textContent = `${points > 0 ? '+' : ''}${points.toFixed(1)} 个百分点`;
    change.className = `delta ${points > 0 ? 'up' : points < 0 ? 'down' : 'muted'}`;
  }
  const foot = document.createElement('small');
  foot.textContent = detail;
  cell.append(change, foot);
}

function compareTable(chart, baseline, candidate) {
  const before = new Map(Object.entries(baseline.panels[chart.id] ?? {}));
  const after = new Map(Object.entries(candidate.panels[chart.id] ?? {}));
  const body = document.createElement('tbody');
  const percent = (value) => (value === null ? '未评分' : `${(value * 100).toFixed(1)}%`);
  const labels = [...new Set([...before.keys(), ...after.keys()])];
  labels.sort((a, b) =>
    a.toLowerCase() < b.toLowerCase() ? -1 : a.toLowerCase() > b.toLowerCase() ? 1 : 0,
  );
  for (const label of labels) {
    const old = before.get(label) ?? [];
    const next = after.get(label) ?? [];
    const row = body.insertRow();
    const heading = document.createElement('th');
    heading.scope = 'row';
    heading.textContent = label;
    row.append(heading);

    const sameCohort = sameCoverageCohort(old, next);
    for (let i = 0; i < chart.coverage; i++) {
      const [left, right] = [old, next].map((cases) => {
        if (!cases.length || cases.some((sample) => sample.coverage[i] == null)) return null;
        return cases.filter((sample) => sample.coverage[i]).length / cases.length;
      });
      const labels = [old, next].map((cases, j) => {
        if (!cases.length) return '无此路线';
        const value = [left, right][j];
        return value === null ? '未测' : `${Math.round(value * cases.length)}/${cases.length}`;
      });
      compareCell(
        row.insertCell(),
        left,
        right,
        labels,
        sameCohort && left !== null && right !== null ? right - left : null,
        sameCohort ? '' : '样本或评分方法不同',
      );
    }
    for (let i = 0; i < chart.scores; i++) {
      const { left, right, common, counts } = scoreComparison(old, next, i);
      const labels = [
        old.length ? percent(left) : '无此路线',
        next.length ? percent(right) : '无此路线',
      ];
      compareCell(
        row.insertCell(),
        left,
        right,
        labels,
        common ? right - left : null,
        `共同评分 ${common} 例 · A 有分 ${counts[0]}/${old.length} · B 有分 ${counts[1]}/${next.length}`,
      );
    }
  }
  return body;
}

function mountComparison() {
  const runs = JSON.parse(document.getElementById('archived-runs').textContent);
  const compare = document.getElementById('compare');
  const before = document.getElementById('run-before');
  const after = document.getElementById('run-after');
  const status = document.getElementById('comparison-status');
  const currentNotes = document.querySelectorAll('.current-only, .current-source');
  const comparisonNote = document.querySelector('.comparison-only');
  const charts = [...document.querySelectorAll('table[data-panel]')].map((table) => {
    const coverage = Number(table.dataset.coverage);
    return {
      table,
      id: table.dataset.panel,
      coverage,
      scores: table.tHead.rows[0].cells.length - coverage - 1,
      original: table.tBodies[0],
    };
  });

  const runTime = (run) => Date.parse(run.capturedAt);
  const optionLabel = (run) => `${run.name} · ${run.capturedAt.replace('T', ' ')}`;
  runs.forEach((run, index) => before.add(new Option(optionLabel(run), index)));
  before.disabled = runs.length < 2;
  before.addEventListener('change', () => {
    const previous = after.value;
    after.replaceChildren(new Option('选择运行', ''));
    const baselineTime = before.value === '' ? NaN : runTime(runs[before.value]);
    runs.forEach((run, index) => {
      if (runTime(run) > baselineTime) after.add(new Option(optionLabel(run), index));
    });
    after.disabled = after.options.length === 1;
    if ([...after.options].some((option) => option.value === previous)) after.value = previous;
    render();
  });
  after.disabled = true;
  after.addEventListener('change', render);
  compare.hidden = false;

  function render() {
    const selected = before.value !== '' && after.value !== '';
    const active = selected && runTime(runs[after.value]) > runTime(runs[before.value]);
    const baseline = runs[before.value];
    const candidate = runs[after.value];
    for (const chart of charts) {
      const current = chart.table.tBodies[0];
      const next = active ? compareTable(chart, baseline, candidate) : chart.original;
      if (next !== current) current.replaceWith(next);
    }
    currentNotes.forEach((note) => {
      note.hidden = active;
    });
    comparisonNote.hidden = !active;
    if (active) {
      status.textContent = `正在对比 ${baseline.name} → ${candidate.name}。`;
    } else if (runs.length < 2) {
      status.textContent = `已保存 ${runs.length} 次运行。保存至少两次即可对比。`;
    } else {
      status.textContent =
        before.value !== '' && after.disabled
          ? '这次基准之后没有已保存的运行。'
          : '先选基准 A，再选保存时间更晚的对照 B。';
    }
  }

  render();
}

const metricHelp = [...document.querySelectorAll('.metric-help')];

function positionMetricHelp(help) {
  const trigger = help.querySelector('summary').getBoundingClientRect();
  const tip = help.querySelector('span');
  const width = Math.min(304, window.innerWidth * 0.8);
  tip.style.left = `${Math.max(8, Math.min(trigger.right - width, window.innerWidth - width - 8))}px`;
  tip.style.top = `${trigger.bottom}px`;
  const bounds = tip.getBoundingClientRect();
  if (bounds.bottom > window.innerHeight - 8) {
    tip.style.top = `${Math.max(8, trigger.top - bounds.height)}px`;
  }
}

for (const help of metricHelp) {
  help.addEventListener('pointerenter', () => {
    delete help.dataset.dismissed;
    positionMetricHelp(help);
  });
  help.addEventListener('pointerleave', () => {
    delete help.dataset.dismissed;
  });
  help.addEventListener('toggle', () => {
    if (help.open) {
      delete help.dataset.dismissed;
      positionMetricHelp(help);
    }
  });
}

window.addEventListener(
  'scroll',
  () => {
    metricHelp.filter((help) => help.open || help.matches(':hover')).forEach(positionMetricHelp);
  },
  true,
);
window.addEventListener('resize', () =>
  metricHelp.filter((help) => help.open).forEach(positionMetricHelp),
);

document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') {
    metricHelp.forEach((help) => {
      help.open = false;
      help.dataset.dismissed = '';
    });
  }
});

mountComparison();
