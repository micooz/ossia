import { track } from './analytics.js';

const buttons = [...document.querySelectorAll('[data-version]')];
const players = [...document.querySelectorAll('audio')];
const scores = [...document.querySelectorAll('.paper img')];
const error = document.querySelector('[role="alert"]');
const messages = document.querySelector('[data-success]');
const heard = new Set();

function selectVersion(index) {
  buttons.forEach((button, i) => {
    button.setAttribute('aria-pressed', String(i === index));
    scores[i].hidden = players[i].hidden = i !== index;
    if (i !== index) players[i].pause();
  });
}

players.forEach((player, index) => {
  const version = buttons[index].dataset.version;
  player.addEventListener('playing', () => {
    error.hidden = true;
    if (heard.has(version)) return;
    heard.add(version);
    track('piano_play', { arrangement: version });
    if (heard.size === players.length) track('piano_compare');
  });
  buttons[index].addEventListener('click', async () => {
    selectVersion(index);
    player.currentTime = 0;
    try {
      await player.play();
    } catch (reason) {
      // A quick change of version can interrupt a pending play request.
      if (!player.hidden && reason.name !== 'AbortError') error.hidden = false;
    }
  });
});

document
  .querySelector('a[download]')
  .addEventListener('click', () => track('score_download_click'));
document.querySelectorAll('[data-copy]').forEach((button) => {
  button.addEventListener('click', async () => {
    const status = button.parentElement.querySelector('[role="status"]') ?? messages;
    const link = button.dataset.copy === 'link';
    const text = link
      ? document.querySelector('link[rel="canonical"]').href
      : document.querySelector('blockquote').innerText.trim();
    try {
      await navigator.clipboard.writeText(text);
      status.textContent = messages.dataset.success;
      track(link ? 'piano_link_copy' : 'piano_prompt_copy');
    } catch {
      status.textContent = link ? text : messages.dataset.failure;
    }
  });
});
selectVersion(1);
document.body.classList.add('ready');
