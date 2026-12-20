/* exported audition, payload */
// Run-local classic scripts carry data without fetch or a local HTTP service.
function payload(url) {
  return new Promise((resolve, reject) => {
    const script = document.createElement('script');
    script.src = url;
    script.onload = () => {
      script.remove();
      if (script.payload === undefined) reject(new Error('预览数据无效'));
      else resolve(script.payload);
    };
    script.onerror = () => {
      script.remove();
      reject(new Error('无法读取本次预览文件'));
    };
    document.head.append(script);
  });
}

function stamp(t) {
  return Math.floor(t / 60) + ':' + String(Math.floor(t % 60)).padStart(2, '0');
}

function drumName(key) {
  return (
    [
      '底鼓',
      '底鼓',
      '边击',
      '军鼓',
      '拍手',
      '军鼓',
      '低嗵',
      '闭镲',
      '低嗵',
      '踏镲',
      '嗵鼓',
      '开镲',
      '嗵鼓',
      '嗵鼓',
      '吊镲',
      '高嗵',
      '叮镲',
      '中国镲',
      '镲铃',
      '铃鼓',
      '吊镲',
      '牛铃',
      '吊镲',
      '颤音',
      '叮镲',
    ][key - 35] || '打击'
  );
}

// A deterministic, self-contained percussion kit, independent of installed sound packs.
function drumBuffer(ctx, key) {
  const kick = key === 35 || key === 36,
    tom = [41, 43, 45, 47, 48, 50].includes(key);
  const metallic = [42, 44, 46, 49, 51, 52, 53, 55, 57, 59].includes(key);
  const b = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * 0.42), ctx.sampleRate),
    a = b.getChannelData(0);
  let seed = key + 1,
    previous = 0;
  for (let i = 0; i < a.length; i++) {
    const t = i / ctx.sampleRate;
    seed = (seed * 16807) % 2147483647;
    const noise = seed / 1073741824 - 1;
    const tone = Math.sin(
      2 * Math.PI * t * ((kick ? 53 : tom ? 100 + (key - 41) * 12 : 185) + 80 * Math.exp(-32 * t)),
    );
    a[i] = metallic
      ? (noise - previous) * 0.35 * Math.exp(-(key === 42 || key === 44 ? 49 : 10) * t)
      : (kick || tom ? tone * 0.85 : noise * 0.65 + tone * 0.25) * Math.exp(-14 * t);
    previous = noise;
  }
  return b;
}

function nearest(bank, key) {
  return bank.reduce((a, b) => (Math.abs(a[0] - key) <= Math.abs(b[0] - key) ? a : b));
}

function audition(tracks, read, signal) {
  const bar = el('listen');
  if (!tracks.length) {
    bar.textContent = '本例没有可试听的音频或 MIDI。';
    return;
  }
  bar.innerHTML = `<div class="listenTracks">${tracks.map((m, i) => `<button data-track="${i}">${esc(m.title)}</button>`).join('')}<small>统一试听 · Salamander 钢琴 / 合成鼓组</small></div>
  <div class="transport"><button id="play" aria-label="播放">▶</button><output id="position"></output>
  <input id="seek" type="range" min="0" value="0" step="0.01" aria-label="播放位置">
  <span id="duration"></span><select id="speed" aria-label="播放速度">${[0.5, 0.75, 1, 1.25, 1.5, 2].map((v) => `<option value="${v}" ${v === 1 ? 'selected' : ''}>${v}×</option>`).join('')}</select></div><p id="listenError" role="status"></p>`;
  const play = el('play'),
    seek = el('seek'),
    speed = el('speed');
  const buttons = [...bar.querySelectorAll('[data-track]')];
  const samples = new Map();
  let ctx,
    audio,
    timer,
    frame,
    epoch = 0,
    voices = new Set(),
    start = 0,
    anchor = 0,
    rate = 1,
    active = false,
    ready = false,
    current;
  function position() {
    const now = !ready
      ? start
      : audio
        ? audio.currentTime
        : start + (ctx.currentTime - anchor) * rate;
    return Math.min(current.seconds, Math.max(0, now));
  }
  function paint() {
    const value = position();
    seek.value = value;
    el('position').textContent = stamp(value);
    for (const mark of el('visuals').querySelectorAll('[data-clock]')) {
      mark.style.left = Math.min(100, (100 * value) / Number(mark.dataset.clock)) + '%';
    }
    if (active && ready && (value >= current.seconds || audio?.ended)) {
      stop(current.seconds);
      return;
    }
    if (active) frame = requestAnimationFrame(paint);
  }
  function halt() {
    epoch++;
    clearInterval(timer);
    cancelAnimationFrame(frame);
    if (audio) {
      audio.pause();
      audio.removeAttribute('src');
      audio.load();
      audio = null;
    }
    for (const v of voices) v.stop();
    voices.clear();
    active = ready = false;
  }
  function stop(value = position()) {
    halt();
    start = value;
    play.textContent = '▶';
    play.setAttribute('aria-label', '播放');
    paint();
  }
  async function prepare(m) {
    const notes = await read(m.prefix + m.data);
    const bank = m.bank ? await read(m.prefix + m.bank) : [];
    const keys = new Set(notes.map((n) => (n[4] ? 'd' + n[2] : nearest(bank, n[2])[0])));
    await Promise.all(
      [...keys].map(async (k) => {
        const id = (m.bank || '') + k;
        if (!samples.has(id)) {
          const decoded =
            typeof k === 'string'
              ? drumBuffer(ctx, Number(k.slice(1)))
              : await ctx.decodeAudioData(
                  Uint8Array.from(atob(bank.find((s) => s[0] === k)[1]), (c) => c.charCodeAt(0))
                    .buffer,
                );
          samples.set(id, decoded);
        }
      }),
    );
    return { notes, bank };
  }
  function schedule({ notes, bank }, m) {
    let i = 0;
    anchor = ctx.currentTime + 0.025;
    const tick = () => {
      const now = position();
      while (i < notes.length && notes[i][0] < now + 0.25 * rate) {
        const [on, len, key, velocity, drum] = notes[i++],
          end = on + len;
        if (end <= now) continue;
        const k = drum ? 'd' + key : nearest(bank, key)[0];
        const v = ctx.createBufferSource(),
          gain = ctx.createGain();
        v.buffer = samples.get((m.bank || '') + k);
        const pitch = drum ? 1 : 2 ** ((key - k) / 12);
        v.playbackRate.value = pitch;
        const at = Math.max(ctx.currentTime, anchor + (on - start) / rate),
          off = anchor + (end - start) / rate;
        const offset = Math.max(0, ((now - on) * pitch) / rate);
        if (offset >= v.buffer.duration) continue;
        gain.gain.setValueAtTime((velocity / 127) * (drum ? 0.36 : 0.55), at);
        gain.gain.setTargetAtTime(0, Math.max(at, off), 0.017);
        v.connect(gain).connect(ctx.destination);
        voices.add(v);
        v.onended = () => voices.delete(v);
        v.start(at, offset);
        v.stop(Math.max(off, at) + 0.1);
      }
    };
    tick();
    timer = setInterval(tick, 75);
  }
  async function begin() {
    const m = current,
      id = ++epoch;
    active = true;
    play.textContent = 'Ⅱ';
    play.setAttribute('aria-label', '暂停');
    el('listenError').textContent = '';
    try {
      if (m.kind === 'audio') {
        audio = new Audio(m.prefix + m.file);
        audio.currentTime = start;
        audio.playbackRate = rate;
        await audio.play();
      } else {
        ctx ??= new AudioContext();
        await ctx.resume();
        if (id !== epoch) return;
        const result = await prepare(m);
        if (id !== epoch) return;
        schedule(result, m);
      }
      if (id !== epoch) return;
      ready = true;
      paint();
    } catch (error) {
      if (id !== epoch) return;
      stop();
      el('listenError').textContent = '无法试听 · ' + error.message;
    }
  }
  function update(m, value) {
    const resume = active;
    current = m;
    rate = Number(speed.value);
    seek.max = m.seconds;
    el('duration').textContent = stamp(m.seconds);
    el('listenError').textContent = '';
    buttons.forEach((b, i) => b.setAttribute('aria-pressed', tracks[i] === m));
    stop(Math.min(value, m.seconds));
    if (resume && start < m.seconds) void begin();
  }
  play.onclick = () => {
    if (active) stop();
    else {
      if (start >= current.seconds) start = 0;
      void begin();
    }
  };
  buttons.forEach((b, i) => (b.onclick = () => update(tracks[i], position())));
  speed.onchange = () => update(current, position());
  let scrubbing = false;
  seek.oninput = () => {
    scrubbing ||= active;
    stop(Number(seek.value));
  };
  seek.onchange = () => {
    if (scrubbing && start < current.seconds) void begin();
    scrubbing = false;
  };
  signal.addEventListener(
    'abort',
    () => {
      halt();
      void ctx?.close();
      samples.clear();
    },
    { once: true },
  );
  update(tracks[0], 0);
}

if (typeof document !== 'undefined') Object.assign(globalThis, { audition, payload });
if (typeof module !== 'undefined') module.exports = { stamp, nearest, drumName };
