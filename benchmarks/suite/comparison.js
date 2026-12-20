const desc = ([route, cohort, model, converter, timing, mode, hint]) =>
  `${esc(label(route))} / ${esc(label(cohort))}<small>${esc(info({ model, converter, timing, mode, hint }))}</small>`;
const bar = (n) =>
  n == null ? '—' : `<div class="reading">${pct(n)}<i><u style="width:${n * 100}%"></u></i></div>`;

function inspectPair(
  a,
  b,
  x,
  y,
  back,
  keys = [...new Set([...a.rows, ...b.rows].map((row) => row.key))],
) {
  const r = y || x;
  const valid = x && y && x.controls === y.controls;
  const pick = (run, row) =>
    row ? link(run.href + '#case-' + row.index, '#' + run.id + ' 案例详情') : '';
  const scores = [...new Set([...Object.keys(x?.scores || {}), ...Object.keys(y?.scores || {})])];
  const states = `<div class="pairInfo"><div>A　${statusTag(x)}${pick(a, x)}</div><div>B　${statusTag(y)}${pick(b, y)}</div></div>`;
  const grid = table(
    ['指标', 'A', 'B', '百分点'],
    scores.map((name) => {
      const l = x?.scores[name],
        r = y?.scores[name];
      return [esc(name), pct(l), pct(r), delta(valid && l != null && r != null ? r - l : null)];
    }),
  );
  const details = `<p>${desc(r.group)}</p>${states}
 ${valid ? '' : '<p>案例缺席或控制条件已变，无法计算差值。</p>'}
 ${scores.length ? grid : '<p>此案例没有质量评分。</p>'}`;
  void caseView({
    title: r.case,
    subtitle:
      label(r.group[0]) +
      ' · ' +
      info({
        model: r.group[2],
        converter: r.group[3],
        timing: r.group[4],
        mode: r.group[5],
        hint: r.group[6],
      }),
    sides: [
      { title: 'A · #' + a.id, row: x, prefix: a.prefix },
      { title: 'B · #' + b.id, row: y, prefix: b.prefix },
    ],
    metrics: details,
    summary: details,
    back,
    position: keys.indexOf(r.key),
    total: keys.length,
    go: (i) =>
      inspectPair(
        a,
        b,
        a.rows.find((row) => row.key === keys[i]),
        b.rows.find((row) => row.key === keys[i]),
        back,
        keys,
      ),
  });
}
function renderMetrics(groups, a, b) {
  const query = el('search').value.trim().toLowerCase();
  const list = groups.filter(
    (m) =>
      (!el('route').value || el('route').value === m.group[0]) &&
      (!el('metric').value || el('metric').value === m.name) &&
      (!el('changed').checked || m.changed) &&
      [m.name, ...m.group, ...m.group.map(label)].join(' ').toLowerCase().includes(query),
  );
  const target = el('metrics');
  if (!list.length) {
    target.innerHTML = `<div class="empty">${!groups.length ? '两次评测没有可配对的质量指标。' : el('changed').checked ? '当前筛选范围内没有分数或评分覆盖变化。' : '没有匹配的指标。'} <button class="text" id="again">清除筛选</button></div>`;
    el('again').onclick = () => el('clear').click();
    return;
  }
  target.innerHTML = table(
    [
      '指标',
      '路线与配置',
      'A  #' + a.id,
      'B  #' + b.id,
      '差值（百分点）',
      '配对 / 作品',
      '缺失 / 新增',
    ],
    list.map((m) => [
      `<button class="text">${esc(m.name)}</button>`,
      desc(m.group),
      bar(m.a),
      bar(m.b),
      delta(m.delta),
      m.rows.length - m.lost - m.gained + ' / ' + m.works.size,
      m.lost + ' / ' + m.gained,
    ]),
  );
  function details(i) {
    const m = list[i];
    const cases = table(
      ['案例', 'A', 'B', '百分点'],
      m.rows.map(([name, x, y]) => [
        `<button class="text">${esc(name)}</button>`,
        pct(x),
        pct(y),
        delta(x == null || y == null ? null : y - x),
      ]),
    );
    drawer(
      m.name,
      '#' + a.id + ' 与 #' + b.id + ' 的逐例评分',
      `<p>${desc(m.group)}</p>${cases}<p>选择案例可查看其全部指标。</p>`,
    );
    rowButtons('drawerContent', (j) => {
      const key = m.rows[j][3];
      inspectPair(
        a,
        b,
        a.rows.find((r) => r.key === key),
        b.rows.find((r) => r.key === key),
        () => {
          details(i);
          el('drawerContent').querySelectorAll('tbody button')[j].focus();
        },
        m.rows.map((row) => row[3]),
      );
    });
  }
  rowButtons('metrics', details);
}

function renderAudit(a, b, audit) {
  const checks = new Map(a.checks.map((c) => [c.name, c.status]));
  const items = audit.map(([x, y, reason]) => [
    `<button class="text">${esc((y || x).case)}</button>`,
    desc((y || x).group),
    statusTag(x),
    statusTag(y),
    esc(reason),
  ]);
  for (const c of b.checks) {
    if (checks.get(c.name) !== c.status)
      items.push([
        esc(c.name),
        '附加检查',
        esc(label(checks.get(c.name)) || '—'),
        esc(label(c.status)),
        '检查变化',
      ]);
    checks.delete(c.name);
  }
  for (const [name, stage] of checks)
    items.push([esc(name), '附加检查', esc(label(stage)), '—', '仅 A 有']);
  el('auditTotal').textContent = items.length;
  el('audit').innerHTML = items.length
    ? table(['案例', '路线与配置', 'A', 'B', '变化'], items)
    : '<div class="empty">所有配对案例的功能状态和评分覆盖均一致，没有未配对案例。</div>';
  for (const [i, row] of [...el('audit').querySelectorAll('tbody tr')]
    .slice(0, audit.length)
    .entries()) {
    row.classList.add('inspect');
    row.onclick = () =>
      inspectPair(
        a,
        b,
        audit[i][0],
        audit[i][1],
        null,
        audit.map(([x, y]) => (x || y).key),
      );
  }
}

function renderHistory(runs, baseline, select) {
  const latest = runs.at(-1);
  el('runTotal').textContent = runs.length;
  el('history').innerHTML = table(
    [
      '迭代 / 完成时间',
      '源码',
      '功能通过',
      '有评分',
      '附加检查',
      '总用时 / 任务',
      '运行时对照',
      '选择',
      '报告',
    ],
    runs
      .slice()
      .reverse()
      .map((r) => {
        const prior = runs.find((x) => r.compared && [x.snapshot, x.original].includes(r.compared));
        return [
          `<strong>#${r.id} ${esc(r.label)}</strong> ${r.id === baseline ? badge('基线', 'gold') : ''} ${r === latest ? badge('最新', 'pass') : ''}<small>${esc(r.time.slice(0, 19).replace('T', ' '))}</small>`,
          esc(r.commit.slice(0, 8)) + '<small>' + esc(r.source.slice(0, 8)) + '</small>',
          count(r.rows, (x) => x.ok) + ' / ' + r.rows.length,
          count(r.rows, (x) => Object.keys(x.scores).length > 0) + ' / ' + r.rows.length,
          r.checks.length
            ? count(r.checks, (c) => c.status === 'passed') + ' / ' + r.checks.length
            : '—',
          secs(r.wall) + '<small>' + secs(r.measured) + '</small>',
          prior ? '#' + prior.id : r.compared ? '外部快照' : '—',
          runs.length > 1
            ? `<button aria-label="选择 #${r.id} 为 A" data-a="${r.id}">A</button> <button aria-label="选择 #${r.id} 为 B" data-b="${r.id}">B</button>`
            : '—',
          link(r.href, '完整报告') + '<small>' + link(r.originalHref, '原件') + '</small>',
        ];
      }),
  );
  el('history').onclick = (e) => {
    const { a, b } = e.target.dataset;
    if (a || b) select(a || el('a').value, b || el('b').value);
  };
}

Object.assign(globalThis, { renderAudit, renderHistory, renderMetrics });
