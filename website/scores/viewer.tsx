import {
  createStaticSource,
  ScoreViewer,
  type ScoreMemorySnapshot,
  type ScoreViewerProps,
} from '@ossia/viewer';

import '@ossia/viewer/style.css';
import { ArrowLeft } from 'lucide-react';
import { useCallback, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';

import icon from '../assets/ossia-icon.svg';
import { OpenInOssia } from './OpenInOssia.tsx';

import './actions.css';

const source = createStaticSource(new URL('./manifest.json', location.href));
const scores: ScoreViewerProps['scores'] = JSON.parse(
  document.getElementById('score-list')!.textContent!,
);
const englishTitle = document.title;
const chineseTitle = document.querySelector('title')!.dataset.zh!;
const initialLanguage = document.documentElement.lang === 'zh' ? 'zh-CN' : 'en-US';
if (initialLanguage === 'zh-CN') document.title = chineseTitle;

function WebsiteViewer() {
  const [locale, setLocale] = useState<ScoreViewerProps['locale']>(initialLanguage);
  const snapshot = useRef<(() => Promise<ScoreMemorySnapshot>) | null>(null);
  const onSnapshotReady = useCallback((read: typeof snapshot.current) => {
    snapshot.current = read;
  }, []);
  const back = locale === 'zh-CN' ? '乐谱示例' : 'Scores';
  return (
    <ScoreViewer
      source={source}
      scores={scores}
      locale={locale}
      downloadHref="../../download/"
      onSnapshotReady={onSnapshotReady}
      renderAction={(score) =>
        score.editableSource && (
          <OpenInOssia
            score={score}
            zh={locale === 'zh-CN'}
            read={async () => {
              if (!snapshot.current) throw new Error('Score is still loading');
              return snapshot.current();
            }}
          />
        )
      }
      navigation={
        <a className="examples-back" href="../" aria-label={back} title={back}>
          <img src={icon} width={26} height={26} alt="Ossia" />
          <ArrowLeft size={18} aria-hidden="true" />
        </a>
      }
      onLanguageChange={(next) => {
        const language = next === 'zh-CN' ? 'zh' : 'en';
        document.documentElement.lang = language;
        document.title = language === 'zh' ? chineseTitle : englishTitle;
        setLocale(next);
        try {
          localStorage.setItem('ossia-site-language', language);
        } catch {
          /* Storage can be disabled. */
        }
      }}
    />
  );
}

createRoot(document.getElementById('root')!).render(<WebsiteViewer />);
