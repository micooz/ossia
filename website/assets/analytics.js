const measurementId = 'G-60YL68W26M';
const published = ['ossia.apporz.com', 'micooz.github.io'].includes(location.hostname);

function gtag() {
  window.dataLayer.push(arguments);
}

/** Record a website action with fixed labels. Never send score or clipboard contents. */
export function track(event, labels = {}) {
  if (published) gtag('event', event, labels);
}

if (published) {
  window.dataLayer ??= [];
  gtag('js', new Date());
  gtag('config', measurementId);
  const tag = document.createElement('script');
  tag.async = true;
  tag.fetchPriority = 'low';
  tag.src = 'https://www.googletagmanager.com/gtag/js?id=' + measurementId;
  document.head.append(tag);

  document.querySelectorAll('a[href="https://github.com/micooz/ossia"]').forEach((link) => {
    link.addEventListener('click', () => track('github_click'));
  });
}
