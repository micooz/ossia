import '@ossia/viewer/style.css';
import { I18nProvider } from '@ossia/viewer/i18n.tsx';
import { createRoot } from 'react-dom/client';

import App from './App.tsx';

const root = createRoot(document.getElementById('root')!);
function render() {
  const locale =
    navigator.languages.find((value) => /^(zh|en)(-|$)/i.test(value)) ?? navigator.language;
  const language = locale.toLowerCase().startsWith('zh') ? 'zh-CN' : 'en-US';
  document.documentElement.lang = language;
  root.render(
    <I18nProvider language={language}>
      <App />
    </I18nProvider>,
  );
}
window.addEventListener('languagechange', render);
render();
