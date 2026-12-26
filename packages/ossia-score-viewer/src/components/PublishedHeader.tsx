import { useState, type ReactNode } from 'react';

import type {
  DrawingStroke,
  PlaybackPart,
  ScorePlayback,
  UiLanguage,
} from '../generated/protocol.ts';
import { useI18n } from '../i18n.tsx';
import type { ViewerScore } from '../source.ts';
import { ExportPreview } from './ExportPreview.tsx';
import { ScoreExportButton } from './ScoreExportButton.tsx';
import { ScoreHeaderActions } from './ScoreHeaderActions.tsx';
import { ScoreHelpDialog } from './ScoreHelpDialog.tsx';
import { ScoreInfoDialog } from './ScoreInfoDialog.tsx';
import { ScoreQrCode } from './ScoreQrCode.tsx';
import { ScoreSettingsDialog } from './ScoreSettingsDialog.tsx';
import { ScoreTitleSelector } from './ScoreTitleSelector.tsx';
import { ScoreVersionSelector } from './ScoreVersionSelector.tsx';
import { DropdownMenuRadioGroup, DropdownMenuRadioItem } from './ui/dropdown-menu.tsx';

export interface PublishedControls {
  navigation?: ReactNode;
  scores?: { slug: string; title: ViewerScore['title']; href: string }[];
  downloadHref?: string;
  onLanguageChange?: (language: UiLanguage) => void;
}

export function PublishedHeader({
  score,
  navigation,
  scores,
  children,
  downloadHref = 'https://ossia.apporz.com/download/',
  onLanguageChange,
  parts,
  strokes,
  systems,
  onError,
}: PublishedControls & {
  score: ViewerScore;
  children: ReactNode;
  parts: PlaybackPart[] | null;
  strokes: DrawingStroke[];
  systems?: ScorePlayback['systems'];
  onError: (error: unknown) => void;
  onLanguageChange: (language: UiLanguage) => void;
}) {
  const { t, language } = useI18n();
  const lang = language === 'zh-CN' ? 'zh' : 'en';
  const title = score.title[lang];
  const [versionOpen, setVersionOpen] = useState(false);
  const [selectorOpen, setSelectorOpen] = useState(false);
  const [overflowOpen, setOverflowOpen] = useState(false);
  const [qrOpen, setQrOpen] = useState(false);
  const [exportOpen, setExportOpen] = useState(false);
  const versionControl = (
    <div className="score-version-control">
      <ScoreVersionSelector
        compact
        versionLabel={t('viewerOnlineVersion')}
        open={versionOpen}
        onOpenChange={setVersionOpen}
      >
        <DropdownMenuRadioGroup value="published">
          <DropdownMenuRadioItem value="published">
            {t('viewerOnlineVersion')}
          </DropdownMenuRadioItem>
        </DropdownMenuRadioGroup>
      </ScoreVersionSelector>
    </div>
  );
  const actions = [
    <ScoreExportButton key="export" onClick={() => setExportOpen(true)} />,
    <ScoreQrCode
      key="qr"
      url={location.origin + location.pathname}
      publicLink
      open={qrOpen}
      onOpenChange={setQrOpen}
    />,
    <ScoreSettingsDialog
      key="settings"
      onLanguageChange={onLanguageChange}
      parts={parts}
      onError={onError}
    />,
    <ScoreHelpDialog key="help" localAnnotations />,
  ];
  return (
    <>
      <header className="bar score-topbar" data-score-info={score.rights ? true : undefined}>
        <div className="score-document-controls">
          {navigation}
          <ScoreTitleSelector
            title={title}
            open={selectorOpen}
            onOpenChange={setSelectorOpen}
            selectedId={score.slug}
            items={(scores ?? [{ slug: score.slug, title: score.title, href: location.href }]).map(
              (item) => ({
                id: item.slug,
                title: item.title[lang],
                href: item.href,
              }),
            )}
            onSelect={(item) => window.location.assign(item.href)}
          />
          {score.rights && <ScoreInfoDialog score={score} rights={score.rights} />}
        </div>
        <div className="score-feature-slot">{children}</div>
        <ScoreHeaderActions
          versionControl={versionControl}
          preferCompactVersion={!!score.rights}
          actions={actions}
          qrOpen={qrOpen}
          overflowOpen={overflowOpen}
          setOverflowOpen={setOverflowOpen}
        />
      </header>
      <ExportPreview
        score={score}
        open={exportOpen}
        strokes={strokes}
        maxMeasure={
          exportOpen
            ? systems?.reduce((last, system) => Math.max(last, system.measureEnd), 0)
            : undefined
        }
        onClose={() => setExportOpen(false)}
        downloadHref={downloadHref}
      />
    </>
  );
}
