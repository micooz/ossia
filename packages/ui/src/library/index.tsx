import { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';

import { ToastRegion, useToasts } from '../components/Toast.tsx';
import '../polyfills.ts';
import { I18nProvider, matchSystemLanguage, translate } from '../i18n.tsx';
import { MyScoresPage } from '../main/components/MyScoresPage.tsx';
import { useScoreCopy } from '../main/hooks/useScoreCopy.tsx';

import '../main/main.css';
import './library.css';
import '../components/dialog-scrollbar.css';
import '../legacy-webkit.css';

const language = matchSystemLanguage(navigator.languages);
document.documentElement.lang = language;
document.title = `${translate(language, 'myScores')} - ${translate(language, 'appName')}`;

function Library() {
  const [instance, setInstance] = useState<string | null>(null);
  const { toasts, show, dismiss } = useToasts();
  const copy = useScoreCopy(false, instance, window.location.origin, show);
  useEffect(() => {
    const refresh = () =>
      void fetch('/api/v1/library/instance', { cache: 'no-store' })
        .then(async (response) => {
          if (response.ok) setInstance((await response.json()).instanceId);
        })
        .catch(() => setInstance(null));
    refresh();
    window.addEventListener('focus', refresh);
    return () => window.removeEventListener('focus', refresh);
  }, []);
  return (
    <>
      <main className="library-shell">
        <MyScoresPage
          browser
          native={false}
          runtimeRunning
          runtimeInstanceId={instance}
          copiedId={copy.copied}
          startingService={false}
          notify={show}
          onStartService={() => {}}
        />
      </main>
      {copy.overlay}
      <ToastRegion toasts={toasts} onDismiss={dismiss} />
    </>
  );
}
const root = document.getElementById('root');
if (!root) throw new Error('missing #root');
createRoot(root).render(
  <I18nProvider language={language}>
    <Library />
  </I18nProvider>,
);
