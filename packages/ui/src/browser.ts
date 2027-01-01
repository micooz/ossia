// The classic script in browser-notice.html runs even in browsers that ignore modules.
const notice = document.getElementById('browser-notice')!;
const root = document.getElementById('root')!;
if (notice.hasAttribute('hidden')) {
  notice.dataset.starting = 'true';
  const page =
    root.dataset.entry === 'library' ? import('./library/index.tsx') : import('./score/index.tsx');
  page.then(
    () => notice.remove(),
    (error: unknown) => {
      console.error(error);
      notice.hidden = false;
    },
  );
}
