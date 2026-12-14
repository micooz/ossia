// The Python renderer supplies stable case and control fingerprints for each row.
function compare(left, right) {
  const prior = new Map(left.map((r) => [r.key, r]));
  const metrics = new Map(),
    audit = [];
  let pairs = 0,
    failed = 0,
    recovered = 0,
    lost = 0,
    gained = 0,
    passedA = 0,
    passedB = 0;
  for (const b of right) {
    const a = prior.get(b.key);
    prior.delete(b.key);
    if (!a || a.controls !== b.controls) {
      audit.push([a, b, a ? '控制条件变化' : '仅 B 有']);
      continue;
    }
    pairs++;
    passedA += Number(a.ok);
    passedB += Number(b.ok);
    if (a.ok && !b.ok) failed++;
    if (!a.ok && b.ok) recovered++;
    const changes = [];
    if (a.ok !== b.ok) changes.push(b.ok ? '恢复通过' : '新增失败');
    else if (a.stage !== b.stage) changes.push('阶段变化');
    for (const name of new Set([...Object.keys(a.scores), ...Object.keys(b.scores)])) {
      const id = JSON.stringify([b.group, name]);
      if (!metrics.has(id))
        metrics.set(id, {
          group: b.group,
          name,
          works: new Map(),
          rows: [],
          lost: 0,
          gained: 0,
        });
      const m = metrics.get(id);
      const x = a.scores[name],
        y = b.scores[name];
      m.rows.push([b.case, x, y, b.key]);
      if (x == null) {
        gained++;
        m.gained++;
        changes.push('新增评分 · ' + name);
      } else if (y == null) {
        lost++;
        m.lost++;
        changes.push('失去评分 · ' + name);
      } else {
        if (!m.works.has(b.work)) m.works.set(b.work, [0, 0, 0]);
        const totals = m.works.get(b.work);
        totals[0] += x;
        totals[1] += y;
        totals[2]++;
      }
    }
    if (changes.length) audit.push([a, b, changes.join('，')]);
  }
  for (const a of prior.values()) audit.push([a, null, '仅 A 有']);
  const groups = Array.from(metrics.values());
  for (const m of groups) {
    const works = Array.from(m.works.values());
    const average = (i) =>
      works.length ? works.reduce((s, w) => s + w[i] / w[2], 0) / works.length : null;
    m.a = average(0);
    m.b = average(1);
    m.delta = m.a == null ? null : m.b - m.a;
    m.changed = m.rows.some(([, x, y]) => x !== y);
  }
  groups.sort(
    (a, b) => Number(b.changed) - Number(a.changed) || Math.abs(b.delta) - Math.abs(a.delta),
  );
  return {
    pairs,
    failed,
    recovered,
    passedA,
    passedB,
    lost,
    gained,
    groups,
    audit,
  };
}

function showHistory(catalog) {
  let runs, baseline, latest, a, b, groups;
  const metrics = () => renderMetrics(groups, a, b);
  function filter(metric) {
    const names = new Set(
      groups
        .filter((m) => !el('route').value || el('route').value === m.group[0])
        .map((m) => m.name),
    );
    options('metric', [['', '全部指标'], ...Array.from(names, (v) => [v, v])]);
    if (names.has(metric)) el('metric').value = metric;
    metrics();
  }
  function clear(route = '') {
    el('changed').checked = false;
    el('search').value = '';
    el('route').value = route;
    filter();
  }
  function update() {
    const sameScope = runs.includes(a);
    const route = el('route').value;
    const metric = el('metric').value;
    a = runs.find((r) => r.id === Number(el('a').value));
    b = runs.find((r) => r.id === Number(el('b').value));
    const single = runs.length === 1;
    const scope = el('scope').value;
    el('selection').hidden = el('shortcuts').hidden = single;
    el('linkA').innerHTML = link(a.href, '报告');
    el('linkB').innerHTML = link(b.href, '报告');
    el('pinned').setAttribute('aria-pressed', a.id === baseline && b === latest);
    el('previous').setAttribute(
      'aria-pressed',
      a === runs.at(-2) && b === latest && a.id !== baseline,
    );
    el('pin').innerHTML =
      `将 #${b.id} 设为后续评测的基线，可在仓库根目录执行 <code>python benchmarks/suite/iterations.py baseline ${esc(scope)} ${b.id}</code>`;
    for (const btn of el('history').querySelectorAll('button')) {
      btn.setAttribute(
        'aria-pressed',
        Number(btn.dataset.a) === a.id || Number(btn.dataset.b) === b.id,
      );
    }
    for (const btn of document.querySelectorAll('[data-tab]'))
      btn.hidden = a === b && btn.dataset.tab !== 'archive';
    const routeFilter = (route) => {
      tab('quality');
      clear(route);
      el('switcher').scrollIntoView();
    };
    if (a === b) {
      el('help').onclick = () =>
        drawer(
          '基线与迭代',
          '当前仅显示单次结果',
          '<p>首次完成的评测自动成为基线。后续每次完整评测都会产生独立迭代。</p>',
        );
      tab('archive');
      el('notice').innerHTML =
        (single ? '已有一条完整记录，下次评测完成后即可对比。' : '请选择两次不同的迭代。') +
        '　' +
        link(b.href, '查看 #' + b.id + ' 完整报告');
      el('stats').innerHTML =
        stat('评测案例', b.rows.length, '#' + b.id + ' ' + esc(b.label)) +
        stat(
          '功能通过',
          count(b.rows, (x) => x.ok),
          count(b.rows, (x) => !x.ok) + ' 条失败',
        ) +
        stat(
          '有质量评分',
          count(b.rows, (x) => Object.keys(x.scores).length),
          '按案例计数',
        ) +
        stat('任务用时', clock(b.measured), '含附加检查');
      strips(
        [{ name: '#' + b.id, rows: b.rows }],
        (r) => (location.href = b.href + '#case-' + r.index),
        (route) => (location.href = b.href + '#route-' + route),
      );
      return;
    }
    const result = compare(a.rows, b.rows);
    groups = result.groups;
    const { pairs, passedA, passedB, failed, recovered, lost, gained, audit } = result;
    const skippedA = a.rows.length - pairs,
      skippedB = b.rows.length - pairs;
    const metricsChanged = count(groups, (m) => m.changed),
      total = count(groups, (m) => m.delta != null);
    const up = count(groups, (m) => m.delta > 1e-12),
      down = count(groups, (m) => m.delta < -1e-12);
    el('notice').textContent =
      skippedA || skippedB
        ? `A 有 ${skippedA} 条、B 有 ${skippedB} 条无法配对。请在「功能与覆盖」查看原因。`
        : '';
    el('stats').innerHTML =
      stat('可比案例', pairs, `A 共 ${a.rows.length} 条，B 共 ${b.rows.length} 条`) +
      stat(
        '功能通过',
        pairs ? `${passedA} <span>→</span> ${passedB}` : '—',
        `新增失败 ${failed}　恢复 ${recovered}`,
      ) +
      stat(
        '分组均值变化',
        total ? `<span class="rise">↑</span> ${up}　<span class="fall">↓</span> ${down}` : '—',
        `${total} 项可比，${total - up - down} 项持平`,
      ) +
      stat(
        '任务用时变化',
        signed(b.measured - a.measured, ' 秒'),
        secs(a.measured) + ' → ' + secs(b.measured),
      );
    strips(
      [
        { name: 'A', rows: a.rows },
        { name: 'B', rows: b.rows },
      ],
      (x, y) => inspectPair(a, b, x, y),
      routeFilter,
    );
    el('metricTotal').textContent = groups.length;
    el('changedCount').textContent = '只看变化 (' + metricsChanged + ')';
    renderAudit(a, b, audit);
    options('route', [
      ['', '全部路线'],
      ...Array.from(new Set([...a.rows, ...b.rows].map((m) => m.group[0])), (r) => [r, label(r)]),
    ]);
    if (sameScope) {
      if ([...el('route').options].some((option) => option.value === route))
        el('route').value = route;
      filter(metric);
    } else clear();
    el('help').onclick = () =>
      drawer(
        '比较口径',
        `对照 #${a.id}，目标 #${b.id}`,
        `
     <h3>可比范围</h3><p>只有输入、参考答案、配置、模型及评分环境一致的案例才参与计算。图中每一列对应同一案例，两行分别显示 A 和 B 的功能结果。</p>
     <h3>质量变化</h3><p>差值为 B 减 A，单位为百分点。各项只计两次都有分的案例，先在作品内取平均，再按作品等权计算。即使均值不变，「只看变化」也会列出逐例分数或评分覆盖有变化的指标。</p>
     <p>本次缺失 ${lost} 项评分，新增 ${gained} 项。缺分不计为零分。真实回归样本与训练集的重叠情况未知。</p>
     <h3>执行条件</h3><p>${a.source === b.source ? '两次源码相同。' : '两次的本地源码指纹不同。'}任务用时包括各自的全部任务与附加检查，不含构建。</p>`,
      );
  }
  function select(a, b) {
    el('a').value = a;
    el('b').value = b;
    update();
  }
  function openScope() {
    const group = catalog[el('scope').value];
    runs = group.runs.slice().sort((a, b) => a.time.localeCompare(b.time) || a.id - b.id);
    baseline = group.baseline;
    latest = runs.at(-1);
    el('latest').href = latest.href;
    const items = runs.map((r) => [
      r.id,
      `#${r.id}${r.id === baseline ? ' 基线' : ''}${r === latest ? ' 最新' : ''}　${r.label || r.time.slice(5, 16).replace('T', ' ')}`,
    ]);
    options('a', items);
    options('b', items);
    renderHistory(runs, baseline, select);
    el('pinned').disabled = baseline === latest.id;
    tab('quality');
    select(baseline === latest.id && runs.length > 1 ? runs.at(-2).id : baseline, latest.id);
  }
  const names = Object.keys(catalog);
  if (!names.length) {
    document.querySelector('main').textContent = '还没有完整迭代。';
    return;
  }
  options(
    'scope',
    names.map((name) => [name, label(titleFor(name)) + '　' + catalog[name].runs.length + ' 次']),
  );
  const initial = new URLSearchParams(location.search).get('scope');
  if (names.includes(initial)) el('scope').value = initial;
  el('scope').onchange = openScope;
  el('a').onchange = el('b').onchange = update;
  el('swap').onclick = () => select(el('b').value, el('a').value);
  el('pinned').onclick = () => select(baseline, latest.id);
  el('previous').onclick = () => select(runs.at(-2).id, latest.id);
  el('route').onchange = () => filter();
  el('clear').onclick = () => clear();
  el('search').oninput = el('metric').onchange = el('changed').onchange = metrics;
  openScope();
}
if (typeof document !== 'undefined') {
  showHistory(catalog);
  reportPicker(catalog);
} else module.exports = compare;
