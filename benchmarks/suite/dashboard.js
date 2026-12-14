const rows = data.rows;
const run = data.view || {};
if (run.reports) reportPicker(run.reports, run);
const prefix = run.prefix || '';
const group = (r) => esc(label(r.route) + ' / ' + info(r));
const stageNames = labels,
  routeNames = labels;
const routes = [...new Set(rows.map((r) => r.route))];
const passed = count(rows, (r) => r.ok),
  scored = count(rows, (r) => Object.keys(r.scores).length);
el('title').textContent =
  label(titleFor(run.scope || data.profile)) + (run.id ? ' #' + run.id : '');
el('runLabel').textContent = [run.label, run.time?.slice(0, 16).replace('T', ' ')]
  .filter(Boolean)
  .join('　');
document.title = el('title').textContent + ' · Ossia';
el('cards').innerHTML =
  stat('功能通过', `${passed}<span> / ${rows.length}</span>`, `${rows.length - passed} 条失败`) +
  stat(
    '有质量评分',
    `${scored}<span> / ${rows.length}</span>`,
    `${rows.length - scored} 条无评分`,
  ) +
  stat('输入文件', data.inventory.inputs, `${data.inventory.work_groups} 个作品或来源组`) +
  stat(
    '任务用时',
    clock(data.measured),
    `附加检查通过 ${count(data.checks, (c) => c.status === 'passed')} / ${data.checks.length} · 另计预览 ${secs(data.preview_seconds)}`,
  );
el('casesTotal').textContent = rows.length;
el('pairTotal').textContent = data.comparisons.length;
el('files').onclick = () =>
  drawer(
    '运行文件',
    el('title').textContent,
    `<div class="files">${link(prefix + 'status.md', '运行状态')}${link(prefix + 'snapshots/complete.json', '质量快照')}${link(prefix + 'suite.json', '执行清单')}${run.original ? link(run.original, '原始报告') : ''}</div>`,
  );
function inspect(row, list = rows) {
  const scores = Object.entries(row.scores);
  const timing = row.notation_timing || row.duet_timing;
  const deltas = [
    ['首音偏差', timing?.first_delta_seconds],
    ['首尾起音跨度差', timing?.span_delta_seconds],
    ['整体偏移', timing?.offset_seconds],
  ]
    .filter(([, value]) => Number.isFinite(value))
    .map(([name, value]) => [name, (value * 1000).toFixed(1) + ' ms']);
  const notes = Object.entries(row.unavailable || {})
    .map(([k, v]) => `<p>${esc(k)}　${esc(v)}</p>`)
    .join('');
  const rating = scores.length
    ? table(
        ['指标', '得分'],
        scores.map(([k, v]) => [esc(k), pct(v)]),
      )
    : '<p>此案例暂无质量评分。</p>';
  const status = statusTag(row) + (!row.ok && row.reason ? ' ' + esc(row.reason) : '');
  void caseView({
    title: row.case,
    subtitle: [label(row.route), label(row.cohort), info(row), statusOf(row)].join(' · '),
    sides: [{ title: '输出', row, prefix }],
    metrics:
      status + rating + (deltas.length ? table(['回放减输入', '时间差'], deltas) : '') + notes,
    summary: status + scores.map(([k, v]) => `<span>${esc(k)} <b>${pct(v)}</b></span>`).join(''),
    position: list.indexOf(row),
    total: list.length,
    go: (i) => inspect(list[i], list),
  });
}
strips([{ name: '', rows }], inspect, (route) => drill('route', route));

const meter = (value, text, color = 'var(--green)') =>
  `<div class="meter" style="--mark:${color}">
    <div class="track" aria-hidden="true"><i style="width:${value * 100}%"></i></div>
    <strong>${esc(text)}</strong>
  </div>`;

// Continuous display scale. These stops do not define pass/fail thresholds.
const scorePalette = [
  [202, 66, 80],
  [202, 88, 33],
  [176, 124, 5],
  [86, 137, 45],
  [0, 132, 111],
];
const rgb = (channels) => `rgb(${channels.join(',')})`;
function scoreColor(value) {
  const position = Math.max(0, Math.min(1, value)) * (scorePalette.length - 1);
  const index = Math.min(Math.floor(position), scorePalette.length - 2);
  const blend = position - index;
  return rgb(
    scorePalette[index].map((channel, i) =>
      Math.round(channel + (scorePalette[index + 1][i] - channel) * blend),
    ),
  );
}
function scoreMeter(value, places = 2) {
  return meter(value, pct(value, places), scoreColor(value));
}
for (const scale of document.querySelectorAll('.scoreScale')) {
  scale.style.setProperty(
    '--scale',
    `linear-gradient(to right, ${scorePalette.map(rgb).join(', ')})`,
  );
}
const failures = Object.entries(data.failures).sort((a, b) => b[1] - a[1]);
const totalFailed = rows.filter((r) => !r.ok).length;
el('failedTotal').textContent =
  totalFailed + ' 条 · 占全部 ' + (rows.length ? pct(totalFailed / rows.length) : '—');
function drill(id, value) {
  for (const key of [...keys, 'query', 'state']) el(key).value = '';
  el(id).value = value;
  refresh();
  tab('case-view');
  el('switcher').scrollIntoView();
}
function drillButton(id, value, label) {
  const button = document.createElement('button');
  button.textContent = label;
  button.onclick = () => drill(id, value);
  return button;
}
el('breakdown').hidden = !routes.length;
for (const route of routes) {
  const subset = rows.filter((r) => r.route === route),
    total = subset.length;
  const passed = subset.filter((r) => r.ok).length,
    scored = subset.filter((r) => Object.keys(r.scores).length).length;
  const taskIds = [...new Set(subset.map((r) => r.task))];
  const seconds = taskIds.reduce((sum, id) => sum + data.task_seconds[id], 0);
  el('lanes').append(drillButton('route', route, routeNames[route]));
  el('lanes').insertAdjacentHTML(
    'beforeend',
    meter(passed / total, passed + ' / ' + total) +
      meter(scored / total, scored + ' / ' + total, 'var(--blue)') +
      '<div>' +
      seconds.toFixed(1) +
      ' s</div>',
  );
  el('metricRoute').add(new Option(routeNames[route], route));
}
for (const [stage, n] of failures) {
  const label = stageNames[stage] || stage;
  el('state').add(new Option(label + '失败', 'stage:' + stage));
  el('failure').append(drillButton('state', 'stage:' + stage, label));
  el('failure').insertAdjacentHTML('beforeend', meter(n / totalFailed, n, 'var(--red)'));
}
if (!failures.length) el('failure').textContent = '功能检查全部通过';
function metricChart() {
  const metric = el('metric').value;
  const groups = data.summary.filter((g) => g.route === el('metricRoute').value);
  el('metricGroups').innerHTML =
    '<small>配置与数据用途</small><small>作品等权均值</small><small style="text-align:right">中位数 · 评分数</small>' +
    groups
      .map((g) => {
        const m = g.metrics[metric];
        return (
          '<div>' +
          group(g) +
          '<small>' +
          esc(labels[g.cohort] || g.cohort) +
          '</small></div>' +
          (m ? scoreMeter(m.mean, 1) : '<div>—</div>') +
          '<div>' +
          (m ? pct(m.median, 1) : '—') +
          ' · ' +
          (m?.n ?? 0) +
          ' / ' +
          g.n +
          '</div>'
        );
      })
      .join('');
}
function metricOptions() {
  const route = el('metricRoute').value;
  const metrics = new Set(
    data.summary.filter((g) => g.route === route).flatMap((g) => Object.keys(g.metrics)),
  );
  const select = el('metric');
  select.replaceChildren();
  for (const k of metrics) select.add(new Option(k, k));
  if (!metrics.size) select.add(new Option('无可用分数', ''));
  const preferred = {
    omr: '识别节奏',
    audio: '转写起音',
    midi: '书面节奏',
  }[route];
  if (metrics.has(preferred)) select.value = preferred;
  metricChart();
}
el('metricRoute').onchange = metricOptions;
el('metric').onchange = metricChart;
el('quality').hidden = !routes.length;
metricOptions();
el('audit').textContent =
  '数据用途　' +
  Object.entries(data.inventory.cohorts)
    .map(([k, n]) => (labels[k] || k) + ' ' + n)
    .join('　') +
  (data.inventory.cohorts.verified ? '' : '　真实独立样本尚未建立。');
if (data.baseline) {
  const paired = data.comparisons.filter((pair) => pair.kind === '版本');
  el('audit').textContent += '　与基线配对 ' + paired.length + ' / ' + rows.length + ' 条。';
}
el('audit').textContent +=
  '　额外检查通过 ' +
  data.checks.filter((c) => c.status === 'passed').length +
  ' / ' +
  data.checks.length +
  '，用时 ' +
  data.checks.reduce((s, c) => s + c.seconds, 0).toFixed(1) +
  ' s。';
el('stages').innerHTML = table(
  ['任务', '完成', '用时', '阶段成功次数'],
  [...new Set(rows.map((r) => r.task))].map((t) => {
    const rs = rows.filter((r) => r.task === t),
      stages = {};
    for (const r of rs)
      for (const [key, ok] of Object.entries(r.completion || {}))
        stages[key] = (stages[key] || 0) + Number(ok);
    return [
      esc(t),
      rs.filter((r) => r.ok).length + '/' + rs.length,
      data.task_seconds[t].toFixed(1) + ' s',
      esc(
        Object.entries(stages)
          .map(([k, n]) => k + ' ' + n)
          .join(' · '),
      ),
    ];
  }),
);
function renderGroups() {
  const route = el('groupRoute').value;
  const metric = el('groupMetric').value;
  const groups = data.summary.filter(
    (r) => (!route || r.route === route) && (!metric || Object.hasOwn(r.metrics, metric)),
  );
  el('groupCount').textContent = groups.length + ' / ' + data.summary.length + ' 组';
  const headers = ['指标', '作品等权均值', '中位数', '评分数 / 案例'];
  const heading = headers.map((h) => `<span>${h}</span>`).join('');
  const body = groups.map((r) => {
    const items = Object.entries(r.metrics).filter(([k]) => !metric || metric === k);
    const scores = items
      .map(
        ([name, x]) => `
        <div class="scoreLine">
          <span>${esc(name)}</span>
          ${scoreMeter(x.mean)}
          <span class="median"><span>中位数 </span>${pct(x.median)}</span>
          <span class="coverage"><span>评分数 </span>${x.n} / ${r.n}</span>
        </div>`,
      )
      .join('');
    return [
      `<strong>${esc(label(r.route))} / ${esc(label(r.cohort))}</strong>
        <small>${esc(info(r))}</small><small>功能通过 ${r.ok} / ${r.n}　作品组 ${r.works}</small>`,
      scores || '<small>无可用评分</small>',
    ];
  });
  const target = el('groups');
  target.innerHTML = groups.length
    ? table(['配置与数据用途', '评分'], body)
    : '<div class="empty">没有符合条件的分组。</div>';
  const header = target.querySelector('th:last-child');
  if (header) header.innerHTML = `<div class="scoreLine">${heading}</div>`;
  target.scrollTop = 0;
}
function groupOptions() {
  const route = el('groupRoute').value,
    previous = el('groupMetric').value;
  const metrics = new Set(
    data.summary.filter((r) => !route || route === r.route).flatMap((r) => Object.keys(r.metrics)),
  );
  options('groupMetric', [['', '全部指标'], ...Array.from(metrics, (k) => [k, k])]);
  if (metrics.has(previous)) el('groupMetric').value = previous;
  renderGroups();
}
options('groupRoute', [['', '全部路线'], ...routes.map((r) => [r, label(r)])]);
el('groupRoute').onchange = groupOptions;
el('groupMetric').onchange = renderGroups;
el('resetGroups').onclick = () => {
  el('groupRoute').value = el('groupMetric').value = '';
  groupOptions();
};
groupOptions();
const regressed = new Set();
el('pairs').innerHTML = table(
  ['对照维度', '案例', '配置变化', '变化（百分点）'],
  data.comparisons.map((c) => {
    const a = rows[c.left - 1],
      b = rows[c.right - 1];
    if (
      c.kind === '版本' &&
      (c.failed || c.lost.length || Object.values(c.delta).some((x) => x < 0))
    )
      regressed.add(b.index);
    return [
      esc(c.kind),
      `<button class="text">${esc(b.case)}</button>`,
      (c.kind === '版本' ? '基线' : group(a)) + ' → ' + group(b),
      (c.failed ? '<em>新增失败 </em>' : '') +
        (c.lost.length ? '缺失 ' + esc(c.lost.join('、')) + '　' : '') +
        Object.entries(c.delta)
          .map(
            ([k, x]) =>
              '<span>' +
              esc(k) +
              ' ' +
              (x < 0 ? '<em>' : '<b>') +
              (100 * x).toFixed(1) +
              (x < 0 ? '</em>' : '</b>') +
              '</span>',
          )
          .join(''),
    ];
  }),
);
rowButtons('pairs', (i) => inspect(rows[data.comparisons[i].right - 1]));
for (const check of data.checks) {
  const p = document.createElement('p');
  p.textContent =
    check.name +
    ' · ' +
    check.status +
    ' · ' +
    check.seconds +
    ' s ' +
    (check.fixtures ? JSON.stringify(check.fixtures) : '');
  if (check.report) {
    const a = document.createElement('a');
    a.href = prefix + check.report;
    a.textContent = '查看结果';
    p.append(a);
  }
  el('stages').append(p);
}
const keys = ['route', 'model', 'cohort'];
keys.forEach((k, i) => {
  el(k).add(new Option(['全部路线', '全部模型', '全部用途'][i], ''));
  for (const v of new Set(rows.map((r) => r[k])))
    el(k).add(new Option(labels[v] || routeNames[v] || v, v));
});
function refresh() {
  const q = el('query').value.trim().toLowerCase(),
    state = el('state').value;
  const visible = rows.filter(
    (r) =>
      keys.every((k) => !el(k).value || el(k).value === r[k]) &&
      (!state ||
        (state === 'ok' && r.ok) ||
        state === 'stage:' + r.stage ||
        (state === 'error' && !r.ok) ||
        (state === 'none' && !Object.keys(r.scores).length) ||
        (state === 'lost' && regressed.has(r.index))) &&
      (!q ||
        [r.case, r.feature, r.reason, r.stage, label(r.stage), r.model, r.task, r.converter]
          .join(' ')
          .toLowerCase()
          .includes(q)),
  );
  el('count').textContent =
    `显示 ${visible.length} / ${rows.length} 条，选择案例查看转换效果、评分和诊断。`;
  el('rows').innerHTML = visible.length
    ? table(
        ['案例', '配置', '功能结果', '评分项', '耗时'],
        visible.map((r) => [
          `<button class="text">${esc(r.case)}</button><small>${esc(r.feature)} / ${esc(label(r.cohort))}</small>`,
          group(r),
          statusTag(r),
          Object.keys(r.scores).length,
          secs(r.seconds),
        ]),
      )
    : '<div class="empty">没有匹配的案例，请调整筛选条件。</div>';
  rowButtons('rows', (i) => inspect(visible[i], visible));
}
for (const id of [...keys, 'query', 'state']) el(id).oninput = refresh;
el('reset').onclick = () => {
  for (const id of [...keys, 'query', 'state']) el(id).value = '';
  refresh();
};
refresh();
tab(routes.length ? 'overview' : 'task-view');
function deepLink() {
  const hash = location.hash;
  if (hash === '#groups') {
    tab('group-view');
    el('switcher').scrollIntoView();
    return;
  }
  const row = rows.find((r) => hash === '#case-' + r.index);
  if (row) inspect(row);
  const route = routes.find((r) => hash === '#route-' + r);
  if (route) drill('route', route);
}
deepLink();
window.addEventListener('hashchange', deepLink);
