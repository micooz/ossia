import { createStaticSource, ScoreViewer, type ScoreViewerProps } from '@ossia/viewer';

import '@ossia/viewer/style.css';
import { ArrowLeft } from 'lucide-react';
import { useState } from 'react';
import { createRoot } from 'react-dom/client';

import icon from '../assets/ossia-icon.svg';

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
  const back = locale === 'zh-CN' ? '乐谱示例' : 'Scores';
  return (
    <ScoreViewer
      source={source}
      scores={scores}
      locale={locale}
      downloadHref="../../download/"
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
