function updateLanguage(language) {
  document.documentElement.lang = language;
  document.title = language === 'zh' ? '乐谱示例 · Ossia' : 'Sample scores · Ossia';
  document.querySelector('meta[name="description"]').content = document
    .querySelector(`.intro [lang="${language}"]`)
    .textContent.trim();
}

updateLanguage(document.documentElement.lang);
document.querySelector('.language').addEventListener('click', () => {
  const language = document.documentElement.lang === 'zh' ? 'en' : 'zh';
  updateLanguage(language);
  try {
    localStorage.setItem('ossia-site-language', language);
  } catch {
    // Switching still works for this page if storage is disabled.
  }
});
