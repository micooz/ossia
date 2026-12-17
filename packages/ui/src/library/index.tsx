import '../polyfills.ts';
import { createRoot } from 'react-dom/client';

import { I18nProvider, matchSystemLanguage, translate } from '../i18n.tsx';
import { MyScoresPage } from '../main/components/MyScoresPage.tsx';

import '../main/main.css';
import './library.css';
import '../components/dialog-scrollbar.css';
import '../legacy-webkit.css';

const language = matchSystemLanguage(navigator.languages);
document.documentElement.lang = language;
document.title = `${translate(language, 'myScores')} - ${translate(language, 'appName')}`;

const root = document.getElementById('root');
if (!root) throw new Error('missing #root');
createRoot(root).render(
  <I18nProvider language={language}>
    <main className="library-shell">
      <MyScoresPage
        browser
        native={false}
        runtimeRunning
        runtimeInstanceId={null}
        startingService={false}
        notify={() => {}}
        onStartService={() => {}}
      />
    </main>
  </I18nProvider>,
);
