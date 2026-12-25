export function setupLightbox(dialog) {
  if (typeof dialog.showModal !== 'function') return;
  const root = document.documentElement;
  const image = dialog.querySelector('img');
  const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
  let source;
  let animation;

  // Measure the thumbnail again on return in case the viewport changed.
  function thumbnailTransform() {
    const from = source.getBoundingClientRect();
    const to = image.getBoundingClientRect();
    const x = from.left + from.width / 2 - (to.left + to.width / 2);
    const y = from.top + from.height / 2 - (to.top + to.height / 2);
    return `translate(${x}px, ${y}px) scale(${from.width / to.width}, ${from.height / to.height})`;
  }

  function close() {
    if (dialog.classList.contains('is-closing')) return;
    const finish = () => {
      source.classList.remove('lightbox-source');
      const link = source.closest('[data-lightbox]');
      dialog.close();
      root.style.removeProperty('--lightbox-gutter');
      if (document.activeElement === link) {
        link.classList.add('lightbox-return');
        link.addEventListener('blur', () => link.classList.remove('lightbox-return'), {
          once: true,
        });
      }
      dialog.classList.remove('is-closing');
    };
    if (reducedMotion.matches || !animation) return finish();
    const current = getComputedStyle(image).transform;
    animation.cancel();
    dialog.classList.add('is-closing');
    animation = image.animate([{ transform: current }, { transform: thumbnailTransform() }], {
      duration: 280,
      easing: 'cubic-bezier(.45,0,.2,1)',
    });
    animation.onfinish = finish;
  }

  for (const link of document.querySelectorAll('[data-lightbox]')) {
    link.addEventListener('click', (event) => {
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      source = link.querySelector('img');
      image.src = link.href;
      image.alt = source.alt;
      const gutter = window.innerWidth - root.getBoundingClientRect().width;
      root.style.setProperty('--lightbox-gutter', gutter + 'px');
      dialog.showModal();
      dialog.focus({ preventScroll: true });
      animation = null;
      if (reducedMotion.matches || !image.animate || !image.clientWidth || !image.clientHeight)
        return;
      source.classList.add('lightbox-source');
      animation = image.animate(
        [
          { transform: thumbnailTransform(), easing: 'cubic-bezier(.2,.8,.24,1)' },
          { transform: 'scale(1.014)', offset: 0.78, easing: 'ease-out' },
          { transform: 'none' },
        ],
        { duration: 480 },
      );
    });
  }
  dialog.addEventListener('cancel', (event) => {
    event.preventDefault();
    close();
  });
  dialog.querySelector('button').addEventListener('click', close);
  dialog.addEventListener('click', (event) => {
    if (event.target === dialog) close();
  });
}
