import { useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';

import { checkLanSession, lanReader } from '../components/lanAccess.ts';
import { ToastRegion, useToasts } from '../components/Toast.tsx';
import type { RuntimeInfo } from '../generated/protocol.ts';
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
  const [root, setRoot] = useState<string>();
  const [lanBaseUrl, setLanBaseUrl] = useState<string | null>(null);
  const { toasts, show, dismiss } = useToasts();
  const copy = useScoreCopy(false, instance, window.location.origin, show, undefined, root);
  useEffect(() => {
    const controller = new AbortController();
    let pending = false;
    async function refresh() {
      if (pending || document.hidden) return;
      pending = true;
      try {
        const response = await fetch('/api/v1/library/instance', {
          cache: 'no-store',
          signal: controller.signal,
        });
        checkLanSession(response);
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        const info: Pick<RuntimeInfo, 'instanceId' | 'webBaseUrl'> & { tlsRoot?: string } =
          await response.json();
        if (lanReader) setRoot(info.tlsRoot);
        setInstance(info.instanceId);
        setLanBaseUrl(info.webBaseUrl);
      } catch {
        // Hide stale links without interrupting a score copy on a transient failure.
        setLanBaseUrl(null);
      } finally {
        pending = false;
      }
    }
    void refresh();
    const timer = window.setInterval(refresh, 2000);
    window.addEventListener('focus', refresh);
    return () => {
      controller.abort();
      window.clearInterval(timer);
      window.removeEventListener('focus', refresh);
    };
  }, []);
  return (
    <>
      <main className="library-shell">
        <MyScoresPage
          browser
          native={false}
          runtimeRunning
          runtimeInstanceId={instance}
          lanBaseUrl={lanBaseUrl}
          copiedId={copy.copied}
          websiteScore={copy.imported}
          onRevealed={copy.clearImported}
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
