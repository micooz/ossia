/* exported caseView */
let inspection;
function leaveCase() {
  inspection?.abort();
  inspection = null;
  el('drawer').classList.remove('caseView', 'expanded');
}
el('drawer').addEventListener('close', () => {
  // A hash change can reopen the dialog before its queued close event.
  if (el('drawer').open) return;
  leaveCase();
  el('drawerContent').replaceChildren();
});

function plot(item, values) {
  const canvas = document.createElement('canvas');
  const audio = item.kind === 'audio';
  canvas.width = Math.max(1400, Math.min(8000, Math.ceil(item.seconds * 36)));
  canvas.height = 700;
  canvas.setAttribute('aria-label', audio ? '音频波形' : 'MIDI 钢琴卷帘');
  const c = canvas.getContext('2d'),
    w = canvas.width,
    h = canvas.height;
  c.fillStyle = '#fafbf9';
  c.fillRect(0, 0, w, h);
  c.font = '22px sans-serif';
  const step = Math.max(1, Math.ceil((item.seconds * 110) / w));
  for (let s = 0; s < item.seconds; s += step) {
    const x = (s / item.seconds) * w;
    c.fillStyle = '#dfe4e6';
    c.fillRect(x, 0, 2, h);
    c.fillStyle = '#606572';
    c.fillText(stamp(s), x + 8, h - 10);
  }
  if (audio) {
    c.fillStyle = '#167963';
    const scale = (h - 96) / Math.max(1, ...values);
    values.forEach((v, i) =>
      c.fillRect(
        (i * w) / values.length,
        (h - 32 - v * scale) / 2,
        Math.ceil(w / values.length),
        Math.max(2, v * scale),
      ),
    );
  } else {
    const pitches = new Set(),
      drums = new Set();
    for (const n of values) (n[4] ? drums : pitches).add(n[2]);
    const rows = [];
    for (let k = Math.max(...pitches); k >= Math.min(...pitches); k--) rows.push(k);
    rows.push(...[...drums].sort((a, b) => b - a).map((k) => 'd' + k));
    const dh = (h - 40) / Math.max(12, rows.length);
    rows.forEach((k, i) => {
      const drum = typeof k === 'string';
      if (drum ? i % 2 : [1, 3, 6, 8, 10].includes(k % 12)) {
        c.fillStyle = '#eaeef260';
        c.fillRect(0, i * dh, w, dh);
      }
      if (drum || k % 12 === 0) {
        c.fillStyle = '#656d79';
        c.font = Math.min(dh, 22) + 'px sans-serif';
        c.fillText(
          drum ? drumName(+k.slice(1)) + ' ' + k.slice(1) : 'C' + (k / 12 - 1),
          4,
          (i + 0.8) * dh,
        );
      }
    });
    for (const [on, len, key, velocity, drum] of values) {
      c.fillStyle = drum ? '#b85829' : '#15735d';
      c.globalAlpha = 0.55 + velocity / 300;
      c.fillRect(
        (on / item.seconds) * w,
        rows.indexOf(drum ? 'd' + key : key) * dh + 1,
        Math.max(3, ((drum ? 0.08 : len) / item.seconds) * w - 1),
        Math.max(2, dh - 2),
      );
    }
  }
  return canvas;
}

function pane(node, items, read, sync) {
  const select = node.querySelector('select'),
    view = node.querySelector('.viewport'),
    tools = node.querySelector('.pageTools');
  const button = (id) => node.querySelector('[data-act="' + id + '"]');
  const state = { page: 1, zoom: 100 };
  let media;
  async function draw() {
    const m = media;
    const sheet = document.createElement('div');
    sheet.className = 'paper';
    sheet.style.width = state.zoom + '%';
    view.replaceChildren(sheet);
    view.scrollTop = view.scrollLeft = 0;
    const total = m.pages?.length;
    button('page').textContent = total ? state.page + ' / ' + total : '';
    button('prev').disabled = !total || state.page <= 1;
    button('next').disabled = !total || state.page >= total;
    button('fit').textContent = state.zoom + '%';
    button('out').disabled = state.zoom <= 50;
    button('in').disabled = state.zoom >= 400;
    tools.hidden = !!m.error || m.kind === 'source';
    try {
      if (m.error) throw new Error(m.error);
      if (m.pages) {
        const page = m.pages[state.page - 1];
        if (!page) throw new Error('此版本没有第 ' + state.page + ' 页');
        const img = document.createElement('img');
        img.alt = m.label + ' · 第 ' + state.page + ' 页';
        img.onerror = () => {
          sheet.textContent = '无法读取谱面图片';
        };
        img.src = m.prefix + page;
        sheet.append(img);
      } else {
        const values = await read(m.prefix + m.data);
        if (!sheet.isConnected) return;
        if (m.kind === 'source') {
          const pre = document.createElement('pre');
          pre.textContent = values;
          sheet.append(pre);
        } else {
          const marker = document.createElement('i');
          marker.dataset.clock = m.seconds;
          marker.style.left =
            Math.min(100, (100 * Number(el('seek')?.value || 0)) / m.seconds) + '%';
          sheet.append(plot(m, values), marker);
        }
      }
    } catch (e) {
      sheet.classList.add('unavailable');
      sheet.textContent = e.message;
    }
  }
  function set(key, value) {
    if (!media || (key === 'page' && !media.pages)) return;
    state[key] = value;
    void draw();
  }
  if (!items.length) {
    select.hidden = tools.hidden = true;
    view.textContent = '本次没有可显示的文件';
    return { set };
  }
  items.forEach((m, i) => select.add(new Option(m.label, i)));
  select.onchange = () => {
    media = items[+select.value];
    state.page = 1;
    state.zoom = 100;
    void draw();
  };
  for (const [act, key, change] of [
    ['prev', 'page', -1],
    ['next', 'page', 1],
    ['in', 'zoom', 25],
    ['out', 'zoom', -25],
    ['fit', 'zoom', 0],
  ]) {
    button(act).onclick = () => {
      set(key, change ? state[key] + change : 100);
      sync(key, state[key]);
    };
  }
  select.onchange();
  return { set };
}

function paneHtml(name, items) {
  const links = items
    .map(
      (m) =>
        `<a download="${esc(m.name)}" title="${esc(m.name)}" href="${esc(m.prefix + m.file)}">${esc(m.label)} · ${esc(m.name.split('.').pop().toUpperCase())}</a>`,
    )
    .join('');
  return `<section class="mediaPane"><header><strong>${esc(name)}</strong><select aria-label="${esc(name)}内容"></select>
    <div class="pageTools"><button aria-label="上一页" data-act="prev">‹</button><span data-act="page"></span><button aria-label="下一页" data-act="next">›</button><button data-act="out" aria-label="缩小">−</button><button data-act="fit" title="适应宽度" aria-label="适应宽度"></button><button data-act="in" aria-label="放大">+</button></div></header>
    <div class="viewport"></div><footer>${links}</footer></section>`;
}

function visuals(sides, read, signal) {
  const pair = sides.length === 2;
  const all = sides.map(({ row, prefix, title }) =>
    (row?.preview?.media || []).map((m) => ({
      ...m,
      prefix,
      title: (pair ? title + ' · ' : '') + m.label,
    })),
  );
  const output = (list) =>
    list
      .filter((m) => m.role === 'output' || m.role === 'intermediate')
      .sort((a, b) => Number(b.kind === 'pdf') - Number(a.kind === 'pdf'));
  const shared = all.find((list) => list.length) || [];
  const inputs = shared.filter((m) => m.role === 'input');
  const refs = shared.filter((m) => m.role === 'reference');
  const tracks = [...inputs, ...refs, ...all.flatMap(output)].filter(
    (m) => m.seconds && !m.error && !m.playback_error,
  );
  for (const m of [...inputs, ...refs]) m.title = m.label;
  if (pair) tracks.sort((a, b) => Number(b.role === 'output') - Number(a.role === 'output'));
  const issues = sides.flatMap(({ row, title }) =>
    [
      ...(row && !row.ok ? [statusOf(row) + (row.reason ? ' · ' + row.reason : '')] : []),
      ...(row ? row.preview?.issues || ['本次没有预览数据'] : ['本次无对应案例']),
      ...(row?.preview?.media || []).filter((m) => m.error).map((m) => m.label + ' · ' + m.error),
    ].map((msg) => esc(title + ' ' + msg)),
  );
  el('visuals').innerHTML = `<div class="previewModes">
    ${pair ? '<button data-mode="pair">A / B 输出</button>' : ''}
    <button data-mode="input" ${inputs.length ? '' : 'disabled'}>原始输入</button>
    <button data-mode="ref" ${refs.length ? '' : 'disabled'}>${refs.length ? '参考答案' : '无参考资料'}</button>
    ${pair ? '<label><input type="checkbox" id="linkpage" checked>联动翻页</label><label><input type="checkbox" id="linkzoom" checked>联动缩放</label>' : ''}
    </div><div class="spread"></div><div id="listen"></div><p class="issue">${issues.join('　')}</p>`;
  audition(tracks, read, signal);
  const modes = el('visuals').querySelectorAll('[data-mode]');
  function layout(mode) {
    modes.forEach((b) => b.setAttribute('aria-pressed', b.dataset.mode === mode));
    const columns = sides.map((s, i) => [s.title, output(all[i])]);
    if (mode !== 'pair') columns.unshift(mode === 'ref' ? ['参考答案', refs] : ['输入', inputs]);
    const spread = el('visuals').querySelector('.spread');
    spread.innerHTML = columns.map((args) => paneHtml(...args)).join('');
    const panes = Array.from(spread.children, (node, i) =>
      pane(node, columns[i][1], read, (key, v) => {
        if (pair && el('link' + key).checked)
          panes.forEach((p, j) => {
            if (j !== i) p.set(key, v);
          });
      }),
    );
  }
  modes.forEach((b) => (b.onclick = () => layout(b.dataset.mode)));
  layout(pair ? 'pair' : 'input');
}

async function caseView({ title, subtitle, sides, metrics, summary, position, total, go, back }) {
  const expanded = el('drawer').open && el('drawer').classList.contains('expanded');
  drawer(
    title,
    subtitle,
    `<div class="caseNav">
    ${back ? '<button class="text" id="back">‹ 逐例评分</button>' : ''}
    <button data-panel="effect">转换效果</button><button data-panel="rating">评测指标</button><button data-panel="diagnosis">诊断信息</button>
    <div><button id="prevCase" ${position ? '' : 'disabled'}>‹ 上一例</button><small>${position + 1} / ${total}</small><button id="nextCase" ${position + 1 < total ? '' : 'disabled'}>下一例 ›</button>
    <button id="expand"></button></div></div>
    <section id="effect"><div id="visuals">正在加载案例…</div><div class="miniScores">${summary}</div></section>
    <section id="rating" hidden>${metrics}</section><section id="diagnosis" hidden></section>`,
  );
  const panel = el('drawer');
  inspection = new AbortController();
  const { signal } = inspection;
  panel.classList.add('caseView');
  panel.classList.toggle('expanded', expanded);
  const zoom = () =>
    (el('expand').textContent = panel.classList.contains('expanded') ? '退出全屏' : '全屏');
  zoom();
  el('expand').onclick = () => {
    panel.classList.toggle('expanded');
    zoom();
  };
  if (back) el('back').onclick = back;
  const tabs = panel.querySelectorAll('[data-panel]');
  for (const btn of tabs) {
    btn.onclick = () => {
      for (const other of tabs) {
        other.setAttribute('aria-pressed', other === btn);
        el(other.dataset.panel).hidden = other !== btn;
      }
      if (btn.dataset.panel !== 'effect' && el('play')?.getAttribute('aria-label') === '暂停')
        el('play').click();
    };
  }
  tabs[0].click();
  el('prevCase').onclick = () => go(position - 1);
  el('nextCase').onclick = () => go(position + 1);
  panel.addEventListener(
    'keydown',
    (e) => {
      if (e.target.matches('input,select') || e.metaKey || e.altKey || e.ctrlKey) return;
      if (['ArrowLeft', 'ArrowRight'].includes(e.key)) {
        e.preventDefault();
        el(e.key === 'ArrowLeft' ? 'prevCase' : 'nextCase').click();
      }
    },
    { signal },
  );
  tabs[0].focus();
  const cache = new Map();
  function read(url) {
    if (!cache.has(url)) cache.set(url, payload(url));
    return cache.get(url);
  }
  await Promise.all(
    sides.map(async (s) => {
      if (!s.row?.detail || s.row.preview) return;
      try {
        s.row = await read(s.prefix + s.row.detail);
      } catch (e) {
        s.row = { ...s.row, preview: { issues: [e.message], media: [] } };
      }
    }),
  );
  if (signal.aborted) return;
  el('diagnosis').innerHTML = sides
    .map(
      (s) =>
        `<h3>${esc(s.title)}</h3><pre>${esc(JSON.stringify(s.row || '无对应案例', null, 2))}</pre>`,
    )
    .join('');
  visuals(sides, read, signal);
}

if (typeof document !== 'undefined') globalThis.caseView = caseView;
