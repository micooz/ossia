import { useState, type ReactNode } from 'react';

import type {
  DrawingStroke,
  SelectionAnnotation,
  PlaybackPart,
  ScorePlayback,
  UiLanguage,
} from '../generated/protocol.ts';
import { lastExportMeasure } from '../hooks/useExportPreview.ts';
import type { PublishedReverb } from '../hooks/usePublishedReverb.ts';
import { useI18n } from '../i18n.tsx';
import type { ViewerScore } from '../source.ts';
import { PublishedExport } from './PublishedExport.tsx';
import { ScoreHeader } from './ScoreHeader.tsx';
import { ScoreInfoDialog } from './ScoreInfoDialog.tsx';
import { ScoreTitleSelector } from './ScoreTitleSelector.tsx';
import { ScoreVersionLabel, ScoreVersionSelector } from './ScoreVersionSelector.tsx';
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
  reverb,
  annotations,
  strokes,
  systems,
  onError,
}: PublishedControls & {
  score: ViewerScore;
  children: ReactNode;
  parts: PlaybackPart[] | null;
  reverb: PublishedReverb;
  annotations: SelectionAnnotation[];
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
            <ScoreVersionLabel title={t('viewerOnlineVersion')} />
          </DropdownMenuRadioItem>
        </DropdownMenuRadioGroup>
      </ScoreVersionSelector>
    </div>
  );
  return (
    <ScoreHeader
      mode="published"
      documentControls={
        <>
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
        </>
      }
      scoreInfo={score.rights && <ScoreInfoDialog score={score} rights={score.rights} />}
      versionControl={versionControl}
      actions={{
        qrUrl: location.origin + location.pathname,
        settings: { onLanguageChange, publishedReverb: reverb, parts, onError },
        renderExport: ({ open, onClose }) => (
          <PublishedExport
            scoreReverb={reverb.value}
            score={score}
            open={open}
            annotations={annotations}
            strokes={strokes}
            maxMeasure={open && systems ? lastExportMeasure(systems) : undefined}
            onClose={onClose}
            downloadHref={downloadHref}
          />
        ),
      }}
    >
      {children}
    </ScoreHeader>
  );
}
