import {
  ChevronDown,
  Download,
  History,
  ScrollText,
  GitCompare,
  RotateCcw,
  Trash2,
} from 'lucide-react';
import { useState, type ReactNode } from 'react';

import type { PlaybackPart, UiLanguage } from '../generated/protocol.ts';
import { useI18n } from '../i18n.tsx';
import type { ViewerScore } from '../source.ts';
import { ExportPreview } from './ExportPreview.tsx';
import { ScoreHeaderActions } from './ScoreHeaderActions.tsx';
import { ScoreHelpDialog } from './ScoreHelpDialog.tsx';
import { ScoreQrCode } from './ScoreQrCode.tsx';
import { ScoreSettingsDialog } from './ScoreSettingsDialog.tsx';
import { Button } from './ui/button.tsx';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
} from './ui/dropdown-menu.tsx';
import { TooltipHint } from './ui/tooltip.tsx';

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
  onError,
}: PublishedControls & {
  score: ViewerScore;
  children: ReactNode;
  parts: PlaybackPart[] | null;
  onError: (error: unknown) => void;
  onLanguageChange: (language: UiLanguage) => void;
}) {
  const { t, language } = useI18n();
  const lang = language === 'zh-CN' ? 'zh' : 'en';
  const title = score.title[lang];
  const [overflowOpen, setOverflowOpen] = useState(false);
  const [qrOpen, setQrOpen] = useState(false);
  const [exportOpen, setExportOpen] = useState(false);
  const versionControl = (
    <div className="score-version-control">
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            variant="ghost"
            size="sm"
            className="score-version-trigger score-selector-trigger"
            aria-label={t('viewerHistory')}
          >
            <History className="score-version-menu-icon score-selector-menu-icon" size={17} />
            <span className="score-selector-label">{t('viewerPublished')}</span>
            <ChevronDown className="score-selector-chevron" size={15} />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent className="score-version-menu" align="end">
          <DropdownMenuLabel>{t('viewerHistory')}</DropdownMenuLabel>
          <DropdownMenuRadioGroup value="published">
            <DropdownMenuRadioItem value="published">{t('viewerPublished')}</DropdownMenuRadioItem>
          </DropdownMenuRadioGroup>
          <DropdownMenuSeparator />
          <DropdownMenuItem disabled>
            <span className="ui-menu-indicator">
              <GitCompare size={15} aria-hidden="true" />
            </span>
            <span>{t('viewerCompare')}</span>
          </DropdownMenuItem>
          <DropdownMenuItem disabled>
            <span className="ui-menu-indicator">
              <RotateCcw size={15} aria-hidden="true" />
            </span>
            <span>{t('restoreVersion')}</span>
          </DropdownMenuItem>
          <DropdownMenuItem disabled>
            <span className="ui-menu-indicator">
              <Trash2 size={15} aria-hidden="true" />
            </span>
            <span>{t('viewerDelete')}</span>
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem asChild>
            <a href={downloadHref}>
              <span className="ui-menu-indicator">
                <Download size={15} aria-hidden="true" />
              </span>
              <span>{t('viewerInstall')}</span>
            </a>
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
  const actions = [
    <TooltipHint key="export" label={t('exportAction')} side="bottom">
      <Button
        type="button"
        variant="ghost"
        size="icon"
        className="topbar-action topbar-export"
        aria-label={t('exportAction')}
        onClick={() => setExportOpen(true)}
      >
        <Download size={17} />
      </Button>
    </TooltipHint>,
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
    <ScoreHelpDialog key="help" readOnly />,
  ];
  return (
    <>
      <header className="bar score-topbar">
        <div className="score-document-controls">
          {navigation}
          <div className="score-title-selector">
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button
                  variant="ghost"
                  size="sm"
                  className="score-title-trigger score-selector-trigger"
                  aria-label={t('chooseScore') + ' · ' + title}
                >
                  <ScrollText className="score-selector-menu-icon" size={17} />
                  <span className="topbar-title score-title-label score-selector-label">
                    {title}
                  </span>
                  <ChevronDown className="score-selector-chevron" size={15} />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="start" className="score-title-menu">
                <DropdownMenuLabel>{t('chooseScore')}</DropdownMenuLabel>
                <DropdownMenuRadioGroup value={score.slug}>
                  {(scores ?? [score]).map((item) => (
                    <DropdownMenuRadioItem
                      key={item.slug}
                      value={item.slug}
                      onSelect={() => {
                        if (item.slug !== score.slug && 'href' in item) location.assign(item.href);
                      }}
                    >
                      <span className="ui-menu-item-title">{item.title[lang]}</span>
                    </DropdownMenuRadioItem>
                  ))}
                </DropdownMenuRadioGroup>
                <DropdownMenuSeparator />
                <DropdownMenuItem asChild>
                  <a href={downloadHref}>
                    <span className="ui-menu-indicator">
                      <Download size={15} aria-hidden="true" />
                    </span>
                    {t('exportDownloadApp')}
                  </a>
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </div>
        <div className="score-feature-slot">{children}</div>
        <ScoreHeaderActions
          versionControl={versionControl}
          actions={actions}
          qrOpen={qrOpen}
          overflowOpen={overflowOpen}
          setOverflowOpen={setOverflowOpen}
        />
      </header>
      <ExportPreview
        score={score}
        open={exportOpen}
        onClose={() => setExportOpen(false)}
        downloadHref={downloadHref}
      />
    </>
  );
}
