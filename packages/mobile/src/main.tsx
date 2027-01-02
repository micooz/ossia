import '@ossia/viewer/style.css';
import { I18nProvider } from '@ossia/viewer/i18n.tsx';
import { createRoot } from 'react-dom/client';

import App from './App.tsx';

const language = navigator.language.toLowerCase().startsWith('zh') ? 'zh-CN' : 'en-US';
document.documentElement.lang = language;
createRoot(document.getElementById('root')!).render(
  <I18nProvider language={language}>
    <App />
  </I18nProvider>,
);
