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
import { detectInstallerTarget } from './site-platform.js';
import translations from './translations.json';

const OSSIA_FEED_ORIGIN = 'https://ossia-releases.maisow.com';
const GITHUB_RELEASES_PAGE = 'https://github.com/micooz/ossia/releases';
const INSTALLERS = {
  'darwin-arm64': 'ossia-darwin-arm64.dmg',
  'darwin-amd64': 'ossia-darwin-amd64.dmg',
  'windows-amd64': 'ossia-windows-amd64.exe',
};
const localeImages = {
  cover: { en: coverEn, zh: coverZh },
  library: { en: libraryEn, zh: libraryZh },
  score: { en: scoreEn, zh: scoreZh },
  agent: { en: agentEn, zh: agentZh },
  updates: { en: updatesEn, zh: updatesZh },
  omr: { en: omrEn, zh: omrZh },
  audio: { en: audioEn, zh: audioZh },
};
const languageButton = document.querySelector('.language');
const navToggle = document.querySelector('.nav-toggle');
const navigation = document.querySelector('.nav');
const meta = document.querySelector('meta[name="description"]');
const dialog = document.querySelector('.lightbox');
const dialogImage = dialog.querySelector('img');
const sourceButtons = [...document.querySelectorAll('[data-download-source]')];
const downloadLinks = [...document.querySelectorAll('[data-download-target]')];
const sourceHints = [...document.querySelectorAll('[data-source-hint]')];

let downloadSource = 'github';

function renderDownloads() {
  sourceButtons.forEach((button) => {
    const active = button.dataset.downloadSource === downloadSource;
    button.classList.toggle('is-active', active);
    button.setAttribute('aria-pressed', String(active));
  });
  sourceHints.forEach((hint) => {
    hint.hidden = hint.dataset.sourceHint !== downloadSource;
  });
  downloadLinks.forEach((link) => {
    const target = link.dataset.downloadTarget;
    const file = INSTALLERS[target];
    link.href =
      downloadSource === 'ossia'
        ? `${OSSIA_FEED_ORIGIN}/${target}/latest/${file}`
        : `${GITHUB_RELEASES_PAGE}/latest/download/${file}`;
  });
}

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
  languageButton.querySelector('span').textContent = lang === 'zh' ? 'English' : '简体中文';
  languageButton.setAttribute(
    'aria-label',
    lang === 'zh' ? 'Switch language to English' : '切换语言为简体中文',
  );
  navigation.setAttribute('aria-label', lang === 'zh' ? '主导航' : 'Main navigation');
  document.title =
    lang === 'zh' ? 'Ossia — AI 原生乐谱制作软件' : 'Ossia — AI-native music notation';
  meta.content =
    lang === 'zh'
      ? 'Ossia 是一款开源、本地优先的 AI 原生乐谱制作软件。用自然语言与 AI Agent 协作创作、改编、标注与打磨出版级乐谱。'
      : 'Ossia is open-source, local-first, AI-native music notation software. Compose, arrange, annotate, and refine engraved scores in conversation with your AI agent.';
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
// Keep the two prompts and their local copy controls in sync.
const downloadComposer = document.querySelector('.setup-composer').cloneNode(true);
downloadComposer.querySelector('.setup-prompt').id = 'download-setup-prompt';
downloadComposer.querySelector('[data-copy]').dataset.copy = 'download-setup-prompt';
document.querySelector('.download-head').after(downloadComposer);

setLanguage(document.documentElement.lang);
renderDownloads();
downloadLinks.forEach((link) => {
  link.addEventListener('click', () => {
    track('installer_click', {
      platform_target: link.dataset.downloadTarget,
      download_source: downloadSource,
    });
  });
});
sourceButtons.forEach((button) => {
  button.addEventListener('click', () => {
    downloadSource = button.dataset.downloadSource;
    renderDownloads();
  });
});
void detectInstallerTarget(navigator.userAgentData).then((target) => {
  if (target) document.querySelector(`[data-current-chip="${target}"]`).hidden = false;
});
const oldAnchors = {
  download: 'download',
  mac: 'guide',
  macos: 'mac-install',
  windows: 'win',
  agent: 'agent',
  updates: 'updates',
  omr: 'omr',
  faq: 'faq',
  main: 'main',
};
function resolveAnchor() {
  const rawAnchor = location.hash.slice(1);
  const base = rawAnchor.replace(/-(en|zh)$/, '');
  const target = document.getElementById(oldAnchors[base] || base);
  if (target && target.id !== rawAnchor) {
    history.replaceState(null, '', '#' + target.id);
    requestAnimationFrame(() => target.scrollIntoView());
  }
}
resolveAnchor();
window.addEventListener('hashchange', resolveAnchor);

function closeNavigation() {
  if (navToggle.getAttribute('aria-expanded') === 'true') {
    navToggle.setAttribute('aria-expanded', 'false');
  }
}

navToggle.addEventListener('click', () => {
  navToggle.setAttribute(
    'aria-expanded',
    String(navToggle.getAttribute('aria-expanded') !== 'true'),
  );
});
document.addEventListener('click', (event) => {
  if (!navToggle.contains(event.target)) closeNavigation();
});
document.addEventListener('focusin', (event) => {
  if (!navigation.contains(event.target) && !navToggle.contains(event.target)) closeNavigation();
});
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && navToggle.getAttribute('aria-expanded') === 'true') {
    closeNavigation();
    navToggle.focus();
  }
});
window.matchMedia('(max-width: 680px)').addEventListener('change', closeNavigation);

languageButton.addEventListener('click', () => {
  setLanguage(document.documentElement.lang === 'zh' ? 'en' : 'zh', true);
});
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
const manualLinks = [...document.querySelectorAll('.manual-nav a[href^="#"]')];
const manualSections = manualLinks
  .map((link) => document.getElementById(link.getAttribute('href').slice(1)))
  .filter(Boolean);
if ('IntersectionObserver' in window && manualSections.length) {
  // Highlight the current guide section in the sticky sidebar while scrolling.
  const setActive = (id) => {
    manualLinks.forEach((link) => {
      const active = link.getAttribute('href') === `#${id}`;
      link.classList.toggle('is-active', active);
      if (active) link.setAttribute('aria-current', 'location');
      else link.removeAttribute('aria-current');
    });
  };
  const observer = new IntersectionObserver(
    (entries) => {
      const visible = entries
        .filter((entry) => entry.isIntersecting)
        .sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top);
      if (visible[0]) setActive(visible[0].target.id);
    },
    { rootMargin: '-18% 0px -65% 0px' },
  );
  manualSections.forEach((section) => observer.observe(section));
}
