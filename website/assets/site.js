import { track } from './analytics.js';
import libraryEn from './library-en.webp';
import libraryZh from './library-zh.webp';
import scoreEn from './score-en.webp';
import scoreZh from './score-zh.webp';
import agentEn from './screenshots/10-agent-connected-en.png';
import agentZh from './screenshots/10-agent-connected.png';
import updatesEn from './screenshots/13-update-settings-en.png';
import updatesZh from './screenshots/13-update-settings.png';
import exportEn from './screenshots/export-en.webp';
import exportZh from './screenshots/export-zh.webp';
import audioEn from './screenshots/model-audio-en.webp';
import audioZh from './screenshots/model-audio-zh.webp';
import omrEn from './screenshots/model-score-en.webp';
import omrZh from './screenshots/model-score-zh.webp';
import practiceEn from './screenshots/practice-en.webp';
import practiceZh from './screenshots/practice-zh.webp';
import translations from './translations.json';

const localeImages = {
  library: { en: libraryEn, zh: libraryZh },
  score: { en: scoreEn, zh: scoreZh },
  agent: { en: agentEn, zh: agentZh },
  practice: { en: practiceEn, zh: practiceZh },
  export: { en: exportEn, zh: exportZh },
  updates: { en: updatesEn, zh: updatesZh },
  omr: { en: omrEn, zh: omrZh },
  audio: { en: audioEn, zh: audioZh },
};
const language = document.querySelector('.language');
const languageButton = language.querySelector('.language-trigger');
const options = language.querySelector('#language-options');
const page = document.documentElement.dataset.page;
const navToggle = document.querySelector('.nav-toggle');
const navigation = document.querySelector('.nav');
const meta = document.querySelector('meta[name="description"]');
const dialog = document.querySelector('.lightbox');
const dialogImage = dialog.querySelector('img');
const englishTitle = document.title;
const englishDescription = meta.content;
const chinesePages = {
  intro: [
    'Ossia — AI 原生乐谱制作软件',
    'Ossia 是一款开源、本地优先的 AI 原生乐谱制作软件。用自然语言与 AI Agent 协作创作、改编、标注与打磨出版级乐谱。',
  ],
  cases: ['案例 · Ossia', '通过实际案例，了解如何用 Ossia 创作、改编和学习乐谱。'],
  scores: ['乐谱示例 · Ossia', '在浏览器中查看、试听和练习 Ossia 乐谱。'],
  download: ['下载 · Ossia', '下载适用于 macOS 或 Windows 的 Ossia，按上手指南完成安装和配置。'],
};

function setLanguage(lang, save = false) {
  document.documentElement.lang = lang;
  document.querySelector('main').lang = lang;
  document
    .querySelectorAll('[data-copy].is-copied')
    .forEach((button) => button.classList.remove('is-copied'));
  document.querySelectorAll('[data-i18n]').forEach((element) => {
    element.textContent = translations[element.dataset.i18n][lang];
  });
  for (const attribute of ['alt', 'aria-label']) {
    document.querySelectorAll(`[data-i18n-${attribute}]`).forEach((element) => {
      element.setAttribute(
        attribute,
        translations[element.getAttribute(`data-i18n-${attribute}`)][lang],
      );
    });
  }
  document.querySelectorAll('[data-locale-image]').forEach((image) => {
    image.src = localeImages[image.dataset.localeImage][lang];
    const link = image.closest('[data-lightbox]');
    if (link) link.href = image.src;
  });
  delete document.documentElement.dataset.translating;
  for (const option of options.querySelectorAll('button')) {
    const active = option.dataset.language === lang;
    option.setAttribute('aria-pressed', String(active));
    if (active) languageButton.querySelector('span').textContent = option.textContent;
  }
  languageButton.setAttribute(
    'aria-label',
    lang === 'zh' ? '选择语言，简体中文' : 'Language, English',
  );
  navigation.setAttribute('aria-label', lang === 'zh' ? '主导航' : 'Main navigation');
  const [title, description] = chinesePages[page];
  document.title = lang === 'zh' ? title : englishTitle;
  meta.content = lang === 'zh' ? description : englishDescription;
  dialog.setAttribute('aria-label', lang === 'zh' ? '查看大图' : 'View image');
  dialog
    .querySelector('button')
    .setAttribute('aria-label', lang === 'zh' ? '关闭大图' : 'Close image');
  if (save) {
    try {
      localStorage.setItem('ossia-site-language', lang);
    } catch {}
  }
}
setLanguage(document.documentElement.lang);

const caseTabs = Array.from(document.querySelectorAll('.cases-tabs [role="tab"]'));

function activateCaseTab(panelId, { focus = false, updateHash = false } = {}) {
  const nextTab = caseTabs.find((tab) => tab.getAttribute('aria-controls') === panelId);
  if (!nextTab) return false;
  for (const tab of caseTabs) {
    const selected = tab === nextTab;
    tab.setAttribute('aria-selected', String(selected));
    tab.tabIndex = selected ? 0 : -1;
    const panel = document.getElementById(tab.getAttribute('aria-controls'));
    if (panel) panel.hidden = !selected;
  }
  if (focus) nextTab.focus();
  if (updateHash && location.hash !== '#' + panelId) {
    history.replaceState(null, '', '#' + panelId);
  }
  return true;
}

for (const [index, tab] of caseTabs.entries()) {
  tab.addEventListener('click', () => {
    activateCaseTab(tab.getAttribute('aria-controls'), { updateHash: true });
  });
  tab.addEventListener('keydown', (event) => {
    let targetIndex;
    if (event.key === 'ArrowRight' || event.key === 'ArrowDown') {
      targetIndex = (index + 1) % caseTabs.length;
    } else if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') {
      targetIndex = (index - 1 + caseTabs.length) % caseTabs.length;
    } else if (event.key === 'Home') {
      targetIndex = 0;
    } else if (event.key === 'End') {
      targetIndex = caseTabs.length - 1;
    } else {
      return;
    }
    event.preventDefault();
    const targetTab = caseTabs[targetIndex];
    activateCaseTab(targetTab.getAttribute('aria-controls'), { focus: true, updateHash: true });
  });
}

// Preserve links to sections of the original single-page site.
function resolveAnchor() {
  if (!location.hash) return;
  const raw = location.hash.slice(1);
  const base = raw.replace(/-(en|zh)$/, '');
  const aliases = new Map([
    ['mac', 'guide'],
    ['macos', 'mac-install'],
    ['windows', 'win'],
  ]);
  const id = aliases.get(base) ?? base;
  if (page === 'intro') {
    const downloadSections = [
      'download',
      'guide',
      'mac-install',
      'win',
      'agent',
      'updates',
      'omr',
      'audio-transcription',
      'faq',
      'check',
      'xattr',
    ];
    let destination;
    if (id === 'cases' || id.startsWith('cases-')) destination = 'cases';
    if (downloadSections.includes(id)) destination = 'download';
    if (destination) {
      const url = new URL('./' + destination + '/', location.href);
      url.search = location.search;
      if (id !== destination) url.hash = id;
      location.replace(url);
      return;
    }
  }
  if (caseTabs.length && activateCaseTab(id)) {
    if (id !== raw) history.replaceState(null, '', '#' + id);
    const casesSection = document.getElementById('cases');
    if (casesSection) requestAnimationFrame(() => casesSection.scrollIntoView());
    return;
  }
  const target = document.getElementById(id);
  if (target && id !== raw) {
    history.replaceState(null, '', '#' + id);
    requestAnimationFrame(() => target.scrollIntoView());
  }
}
resolveAnchor();
window.addEventListener('hashchange', resolveAnchor);

function disclosure(button, panel) {
  function setOpen(open) {
    button.setAttribute('aria-expanded', String(open));
  }
  button.addEventListener('click', () => setOpen(button.getAttribute('aria-expanded') !== 'true'));
  function dismiss(event) {
    if (!panel.contains(event.target) && !button.contains(event.target)) setOpen(false);
  }
  document.addEventListener('click', dismiss);
  document.addEventListener('focusin', dismiss);
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && button.getAttribute('aria-expanded') === 'true') {
      setOpen(false);
      button.focus();
    }
  });
  return setOpen;
}
window.addEventListener('pageshow', (event) => {
  if (!event.persisted) return;
  toggleNavigation(false);
  toggleLanguage(false);
  try {
    const saved = localStorage.getItem('ossia-site-language');
    if (saved === 'zh' || saved === 'en') setLanguage(saved);
  } catch {}
});
const mobile = window.matchMedia('(max-width: 900px)');
const toggleNavigation = disclosure(navToggle, navigation);
mobile.addEventListener('change', () => toggleNavigation(false));
const toggleLanguage = disclosure(languageButton, options);
for (const option of options.querySelectorAll('button')) {
  option.addEventListener('click', () => {
    setLanguage(option.dataset.language, true);
    toggleLanguage(false);
    languageButton.focus();
  });
}
document.querySelectorAll('[data-lightbox]').forEach((link) =>
  link.addEventListener('click', (event) => {
    if (typeof dialog.showModal !== 'function') return;
    event.preventDefault();
    dialogImage.src = link.href;
    dialogImage.alt = link.querySelector('img')?.alt || '';
    dialog.showModal();
  }),
);
dialog.querySelector('button').addEventListener('click', () => dialog.close());
dialog.addEventListener('click', (event) => {
  if (event.target === dialog) dialog.close();
});
document.querySelectorAll('[data-copy]').forEach((button) => {
  let resetTimer;
  button.addEventListener('click', async () => {
    const text = document.getElementById(button.dataset.copy).textContent.trim();
    const label = button.querySelector('[data-i18n]') ?? button;
    const original = label.textContent;
    try {
      if (navigator.clipboard && window.isSecureContext) await navigator.clipboard.writeText(text);
      else {
        const area = document.createElement('textarea');
        area.value = text;
        area.setAttribute('readonly', '');
        area.style.position = 'fixed';
        area.style.opacity = '0';
        document.body.append(area);
        area.select();
        const copied = document.execCommand('copy');
        area.remove();
        if (!copied) throw new Error('copy failed');
      }
      button.classList.add('is-copied');
      if (button.closest('.setup-composer')) {
        track('setup_prompt_copy', { placement: button.closest('.hero') ? 'intro' : 'download' });
      }
      label.textContent = button.closest('main').lang === 'zh' ? '已复制' : 'Copied';
    } catch {
      button.classList.remove('is-copied');
      label.textContent = button.closest('main').lang === 'zh' ? '复制失败' : 'Copy failed';
    }
    clearTimeout(resetTimer);
    resetTimer = setTimeout(() => {
      button.classList.remove('is-copied');
      label.textContent = label.dataset.i18n
        ? translations[label.dataset.i18n][document.documentElement.lang]
        : original;
    }, 1400);
  });
});

const features = document.querySelector('#features');
if (features) {
  const stage = features.querySelector('.feature-stage');
  const steps = [...features.querySelectorAll('.feature-list > li')];
  const controls = [...features.querySelectorAll('.feature-controls button')];
  const motion = matchMedia(
    '(min-width: 901px) and (min-height: 620px) and (prefers-reduced-motion: no-preference)',
  );
  // Keep a fast flick from starting a sequence of overlapping fades.
  const settleMs = 150;
  const minHoldMs = 850;
  let pending;
  let target = -1;
  let lastChange = -Infinity;
  let current = -1;
  function select(index) {
    clearTimeout(pending);
    target = index;
    if (current === index) return;
    lastChange = performance.now();
    current = index;
    steps.forEach((step, i) => {
      step.inert = i !== index;
      step.classList.toggle('is-active', i === index);
      controls[i].setAttribute('aria-pressed', String(i === index));
    });
  }
  function sync() {
    if (!motion.matches) return;
    const { top, height } = features.getBoundingClientRect();
    const range = height - stage.offsetHeight;
    const progress = Math.max(
      0,
      Math.min(1, (parseFloat(getComputedStyle(stage).top) - top) / range),
    );
    const position = progress * steps.length;
    const index = Math.min(steps.length - 1, Math.floor(position));
    if (target !== index) {
      clearTimeout(pending);
      target = index;
      if (current !== target) {
        const delay = Math.max(settleMs, minHoldMs - (performance.now() - lastChange));
        pending = setTimeout(() => select(index), delay);
      }
    }
    stage.style.setProperty('--drift', (position - index - 0.5) * -24 + 'px');
  }
  function layout() {
    features.classList.toggle('is-pinned', motion.matches);
    if (motion.matches) sync();
    else {
      select(current);
      stage.style.removeProperty('--drift');
    }
  }
  controls.forEach((button, i) =>
    button.addEventListener('click', () => {
      select(i);
      if (!motion.matches) return;
      const range = features.offsetHeight - stage.offsetHeight;
      const start =
        features.getBoundingClientRect().top + scrollY - parseFloat(getComputedStyle(stage).top);
      scrollTo({ top: start + (range * (i + 0.5)) / steps.length, behavior: 'instant' });
      sync();
    }),
  );
  features.classList.add('is-ready');
  select(0);
  layout();
  motion.addEventListener('change', layout);
  window.addEventListener('resize', sync);
  window.addEventListener('scroll', sync, { passive: true });
}
