import { CreativeCommons } from 'lucide-react';

import { useI18n } from '../i18n.tsx';
import type { ViewerScore } from '../source.ts';
import { SharedDialog } from './SharedDialog.tsx';

export function ScoreInfoDialog({
  score,
  rights,
}: {
  score: ViewerScore;
  rights: NonNullable<ViewerScore['rights']>;
}) {
  const { t, language } = useI18n();
  const lang = language === 'zh-CN' ? 'zh' : 'en';
  const { edition, sourceUrl, adaptation, license } = rights;
  return (
    <SharedDialog
      title={t('copyrightInformation')}
      triggerLabel={t('copyrightInformation')}
      triggerIcon={<CreativeCommons aria-hidden="true" size={19} />}
      triggerClassName="topbar-action"
      className="score-info"
    >
      <div>
        <strong>{score.title[lang]}</strong>
        <p>
          {score.author?.[lang]} · {t('publicDomainComposition')}
        </p>
      </div>
      <section>
        <h3>{t('sourceEdition')}</h3>
        <a href={sourceUrl} target="_blank" rel="noopener noreferrer">
          {edition}
        </a>
      </section>
      {license && (
        <section>
          <h3>{t('editionLicense')}</h3>
          <p>{license.credit}</p>
          <a href={license.url} target="_blank" rel="noopener noreferrer">
            {license.name}
          </a>
        </section>
      )}
      <section>
        <h3>{t('ossiaStatement')}</h3>
        <p lang={lang}>{adaptation[lang]}</p>
      </section>
    </SharedDialog>
  );
}
