import { track } from './analytics.js';
import coverEn from './cover-en.png';
import coverZh from './cover-zh.png';
import libraryEn from './library-en.webp';
import libraryZh from './library-zh.webp';
import scoreEn from './score-en.webp';
import scoreZh from './score-zh.webp';
import agentEn from './screenshots/10-agent-connected-en.png';
import agentZh from './screenshots/10-agent-connected.png';
import updatesEn from './screenshots/13-update-settings-en.png';
import updatesZh from './screenshots/13-update-settings.png';
import audioEn from './screenshots/model-audio-en.webp';
import audioZh from './screenshots/model-audio-zh.webp';
import omrEn from './screenshots/model-score-en.webp';
import omrZh from './screenshots/model-score-zh.webp';
import translations from './translations.json';

const localeImages = {
  cover: { en: coverEn, zh: coverZh },
  library: { en: libraryEn, zh: libraryZh },
  score: { en: scoreEn, zh: scoreZh },
  agent: { en: agentEn, zh: agentZh },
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
