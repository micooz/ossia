// Shared controls for the two standalone HTML documents.
const el = (id) => document.getElementById(id);
const esc = (value) =>
  String(value ?? '')
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
const labels = {
  daily: '日常评测',
  full: '全量评测',
  omr: '图片与 PDF',
  audio: '音频',
  midi: 'MIDI',
  musicxml: 'MusicXML',
  'input-limits': '输入边界',
  'real-regression': '真实回归 · 重叠未知',
  'synthetic-development': '原创开发',
  'synthetic-holdout': '合成保留',
  fixtures: '固定转换',
  specialist: '专项',
  verified: '真实独立',
  'training-risk': '训练集风险 · 专项',
  'pedal-roundtrip': '延音踏板往返',
  'export-musicxml': '导出 MusicXML',
  import: '导入',
  roundtrip: '往返验证',
  conversion: '转换检查',
  complete: '完成',
  passed: '通过',
  'measured-failures': '失败',
  original: '原始输入',
  lilypond: 'LilyPond',
  ossia: 'Ossia',
};
const label = (v) => (Object.hasOwn(labels, v) ? labels[v] : v);
const titleFor = (name) =>
  name.replace(
    /^(daily|full)(-([a-z]+))?$/,
    (_, p, s, r) => label(p) + (r ? ' / ' + label(r) : ''),
  );
const options = (id, items) =>
  el(id).replaceChildren(...items.map(([v, title]) => new Option(title, v)));
const count = (rows, fn) => rows.filter(fn).length;
const pct = (n, places = 2) => (n == null ? '—' : (100 * n).toFixed(places) + '%');
const clock = (n) =>
  Math.floor(Math.round(n) / 60) + ' 分 ' + String(Math.round(n) % 60).padStart(2, '0') + ' 秒';
const secs = (n) => (n == null ? '—' : n.toFixed(2) + ' 秒');
const signed = (n, unit = '') => (n > 0 ? '+' : n < 0 ? '−' : '') + Math.abs(n).toFixed(2) + unit;
function delta(n) {
  if (n == null) return '—';
  if (Math.abs(n) < 1e-12) return '<span class="quiet">0.00</span>';
  const text = Math.abs(n) < 0.00005 ? (n > 0 ? '+' : '−') + '&lt;0.01' : signed(n * 100);
  return `<strong class="${n > 0 ? 'good' : 'bad'}">${text}</strong>`;
}
const badge = (s, c = '') => `<span class="badge ${c}">${esc(s)}</span>`;
const table = (titles, body) =>
  `<table><thead><tr>${titles.map((t) => `<th scope="col">${esc(t)}</th>`).join('')}</tr></thead><tbody>${body.map((cells) => `<tr>${cells.map((v, i) => `<td data-label="${esc(titles[i])}">${v}</td>`).join('')}</tr>`).join('')}</tbody></table>`;
const stat = (name, value, context) =>
  `<div><div>${name}</div><strong>${value}</strong><div>${context}</div></div>`;
const link = (href, text) =>
  `<a class="file" href="${esc(href)}">${esc(text)}<svg aria-hidden="true" viewBox="0 0 16 16"><path d="M3 13 13 3M4 3h9v9"/></svg></a>`;
const info = (r) =>
  [
    r.model,
    label(r.converter),
    r.timing,
    r.mode === 'original' ? '' : label(r.mode),
    r.hint && Object.keys(r.hint).length ? JSON.stringify(r.hint) : '',
  ]
    .filter(Boolean)
    .join(' / ');
const statusOf = (r) => (!r ? '缺席' : r.ok ? '通过' : '失败 · ' + label(r.stage));
const statusTag = (r) => badge(statusOf(r), !r ? '' : r.ok ? 'pass' : 'fail');
const colors = { pass: '通过', fail: '失败', missing: '无对应案例', excluded: '条件变化' };

function drawer(title, subtitle, body) {
  leaveCase();
  const panel = el('drawer');
  el('drawerTitle').textContent = title;
  el('drawerSub').textContent = subtitle;
  el('drawerContent').innerHTML = body;
  if (!panel.open) panel.showModal();
  panel.scrollTop = 0;
}
el('close').onclick = () => el('drawer').close();
el('drawer').onclick = (e) => {
  if (e.target === el('drawer') && e.clientX < e.target.getBoundingClientRect().left)
    e.target.close();
};
function tab(name) {
  for (const button of document.querySelectorAll('[data-tab]')) {
    const current = button.dataset.tab === name;
    button.setAttribute('aria-pressed', current);
    el(button.dataset.tab).hidden = !current;
  }
}
for (const button of document.querySelectorAll('[data-tab]'))
  button.onclick = () => tab(button.dataset.tab);

// One column per case, aligned by identity. Strip colors represent functionality only.
function strips(lines, open, filter) {
  const columns = new Map();
  for (const [line, { rows }] of lines.entries())
    for (const row of rows) {
      const key = row.key ?? row.index;
      if (!columns.has(key)) columns.set(key, []);
      columns.get(key)[line] = row;
    }
  const routes = new Map(),
    types = new Set(),
    items = [];
  for (const pair of columns.values()) {
    const row = pair.find(Boolean),
      route = row.route || row.group[0];
    if (!routes.has(route)) routes.set(route, []);
    routes.get(route).push(pair);
  }
  el('roll').hidden = !routes.size;
  if (!routes.size) return;
  const rowTags = lines.map((l) => `<span>${esc(l.name)}</span>`).join('');
  const tracks = [...routes]
    .map(([route, pairs]) => {
      const cells = pairs
        .map((pair, idx) => {
          const r = pair.find(Boolean);
          const excluded = pair[0] && pair[1] && pair[0].controls !== pair[1].controls;
          const text =
            lines.map((l, i) => l.name + ' ' + statusOf(pair[i])).join(' / ') +
            (excluded ? ' · 条件变化' : '');
          const id = items.push({ pair, title: r.case + '　' + text }) - 1;
          const bars = lines
            .map((_, i) => {
              const type = !pair[i] ? 'missing' : pair[i].ok ? 'pass' : 'fail';
              types.add(type);
              return `<i class="${type}"></i>`;
            })
            .join('');
          if (excluded) types.add('excluded');
          return `<button tabindex="${idx === 0 ? 0 : -1}" class="note ${excluded ? 'excluded' : ''}" data-note="${id}" aria-label="${esc(items[id].title)}">${bars}</button>`;
        })
        .join('');
      return `<div class="track" style="--n:${pairs.length}"><button class="routeLink" data-route="${esc(route)}">${esc(label(route))}<span>${pairs.length}</span></button><div class="trackBody"><div class="trackTags" ${lines.length === 1 ? 'hidden' : ''}>${rowTags}</div><div class="keys">${cells}</div></div></div>`;
    })
    .join('');
  el('roll').innerHTML =
    `<div class="tracks ${columns.size > 60 ? 'dense' : ''}">${tracks}</div><div class="caption"><div class="legend">${Object.entries(
      colors,
    )
      .filter(([k]) => types.has(k))
      .map(([k, v]) => `<span><i class="${k}"></i>${v}</span>`)
      .join('')}</div><div id="rollHint"></div></div>`;
  const hint = '每列代表一个案例，点击查看结果';
  el('rollHint').textContent = hint;
  for (const btn of el('roll').querySelectorAll('[data-note]')) {
    const { pair, title } = items[btn.dataset.note];
    btn.onmouseenter = btn.onfocus = () => (el('rollHint').textContent = title);
    btn.onmouseleave = btn.onblur = () => (el('rollHint').textContent = hint);
    btn.onkeydown = (e) => {
      const next = {
        ArrowLeft: btn.previousElementSibling,
        ArrowRight: btn.nextElementSibling,
        Home: btn.parentElement.firstElementChild,
        End: btn.parentElement.lastElementChild,
      }[e.key];
      if (!next) return;
      e.preventDefault();
      btn.tabIndex = -1;
      next.tabIndex = 0;
      next.focus();
    };
    btn.onclick = () => open(...pair);
  }
  for (const btn of el('roll').querySelectorAll('[data-route]'))
    btn.onclick = () => filter(btn.dataset.route);
}
function rowButtons(root, fn) {
  for (const [i, row] of el(root).querySelectorAll('tbody tr').entries()) {
    row.classList.add('inspect');
    row.onclick = () => fn(i);
  }
}

function reportPicker(groups, current) {
  const picker = el('reportPicker'),
    toggle = el('chooseReport'),
    list = el('reportList');
  if (!Object.keys(groups).length) return;
  list.innerHTML = Object.entries(groups)
    .map(([name, group]) => {
      const title = label(titleFor(name));
      const sorted = [...group.runs].sort((a, b) => b.time.localeCompare(a.time) || b.id - a.id);
      const entries = sorted
        .map((run, i) => {
          const selected = name === current?.scope && run.id === current.id;
          const date = run.time.slice(0, 16).replace('T', ' ');
          const tags = [
            selected ? badge('当前') : '',
            run.id === group.baseline ? badge('基线', 'gold') : '',
            i === 0 ? badge('最新', 'pass') : '',
          ].join('');
          return `<a href="${esc(run.href)}" ${selected ? 'aria-current="page"' : ''} aria-label="${esc(title)} #${run.id} ${esc(run.label)} ${esc(date)}">
        <div><strong>#${run.id} ${esc(run.label)}</strong><small>${esc(date)}</small></div>
        <div class="tags">${tags}</div>
      </a>`;
        })
        .join('');
      return `<section><h3>${esc(title)}</h3>${entries}</section>`;
    })
    .join('');
  picker.hidden = false;
  const links = [...list.querySelectorAll('a')];
  const active = list.querySelector('[aria-current="page"]');
  function expand(open) {
    list.hidden = !open;
    toggle.setAttribute('aria-expanded', open);
    if (open && active) active.scrollIntoView({ block: 'nearest' });
  }
  toggle.onclick = () => expand(list.hidden);
  picker.onkeydown = (e) => {
    if (e.key === 'Escape' && !list.hidden) {
      e.preventDefault();
      expand(false);
      toggle.focus();
      return;
    }
    if (!['ArrowUp', 'ArrowDown', 'Home', 'End'].includes(e.key)) return;
    e.preventDefault();
    expand(true);
    const index = links.indexOf(e.target);
    if (e.key === 'Home') links[0].focus();
    else if (e.key === 'End') links.at(-1).focus();
    else if (index < 0) (active || links[e.key === 'ArrowUp' ? links.length - 1 : 0]).focus();
    else links[(index + (e.key === 'ArrowUp' ? -1 : 1) + links.length) % links.length].focus();
  };
  list.onclick = (e) => {
    const link = e.target.closest('a');
    if (!link) return;
    if (link === active) e.preventDefault();
    expand(false);
    toggle.focus();
  };
  document.addEventListener('pointerdown', (e) => {
    if (!picker.contains(e.target)) expand(false);
  });
  document.addEventListener('focusin', (e) => {
    if (!picker.contains(e.target)) expand(false);
  });
}

Object.assign(globalThis, {
  clock,
  count,
  delta,
  drawer,
  info,
  link,
  options,
  pct,
  reportPicker,
  rowButtons,
  secs,
  stat,
  strips,
  statusTag,
  table,
});
