import { useLayoutEffect, useState, type ComponentProps, type ReactNode } from 'react';

import { useTouchOnlyInput } from '../hooks/useTouchOnlyInput.ts';
import { ScoreExportButton } from './ScoreExportButton.tsx';
import { ScoreHeaderActions } from './ScoreHeaderActions.tsx';
import { ScoreHelpDialog } from './ScoreHelpDialog.tsx';
import { ScoreQrCode } from './ScoreQrCode.tsx';
import { ScoreSettingsPanel } from './ScoreSettingsPanel.tsx';

interface ScoreActions {
  qrUrl: string | null;
  publicLink?: boolean;
  settings: ComponentProps<typeof ScoreSettingsPanel>;
  exportDisabled?: boolean;
  renderExport: (props: { open: boolean; onClose: () => void }) => ReactNode;
}

interface ScoreHeaderProps {
  mode: 'published' | 'editor' | 'mobile';
  documentControls: ReactNode;
  children: ReactNode;
  versionControl: ReactNode;
  scoreInfo?: ReactNode;
  comparisonActions?: ReactNode;
  actions?: ScoreActions;
}

/** Shared score bar. The host supplies document and version controls and the export data source. */
export function ScoreHeader({
  mode,
  documentControls,
  children,
  versionControl,
  scoreInfo,
  comparisonActions,
  actions,
}: ScoreHeaderProps) {
  const [overflowOpen, setOverflowOpen] = useState(false);
  const [qrOpen, setQrOpen] = useState(false);
  const [exportOpen, setExportOpen] = useState(false);
  const touchOnly = useTouchOnlyInput();
  const published = mode === 'published';
  const available = comparisonActions ? undefined : actions;
  const qrUrl = available?.qrUrl;
  const hasActions = !!available;
  useLayoutEffect(() => {
    if (!qrUrl) setQrOpen(false);
    if (!hasActions) {
      setOverflowOpen(false);
      setExportOpen(false);
    }
  }, [qrUrl, hasActions]);

  const buttons = [];
  if (available) {
    buttons.push(
      <ScoreExportButton
        key="export"
        share={mode === 'mobile'}
        disabled={available.exportDisabled}
        onClick={() => {
          // Dismiss the popover so Escape belongs to the modal.
          setOverflowOpen(false);
          setExportOpen(true);
        }}
      />,
    );
    buttons.push(
      <ScoreQrCode
        key="qr"
        url={available.qrUrl}
        publicLink={available.publicLink ?? published}
        fromDevice={mode === 'mobile'}
        open={qrOpen}
        onOpenChange={setQrOpen}
      />,
    );
    buttons.push(<ScoreSettingsPanel key="settings" {...available.settings} />);
  }

  buttons.push(<ScoreHelpDialog key="help" localAnnotations={published} />);

  return (
    <>
      <header
        className="bar score-topbar"
        data-stack-tools={
          (!comparisonActions && (touchOnly || !!scoreInfo || mode === 'mobile')) || undefined
        }
        data-version={!!versionControl || undefined}
        data-score-info={scoreInfo ? true : undefined}
        data-comparing={comparisonActions ? true : undefined}
      >
        <div className="score-document-controls">
          {documentControls}
          {scoreInfo}
        </div>
        <div className="score-feature-slot">{children}</div>
        {comparisonActions ? (
          <div className="topbar-right">{comparisonActions}</div>
        ) : (
          <ScoreHeaderActions
            versionControl={versionControl}
            touchOnly={touchOnly}
            preferCompactVersion={!!scoreInfo}
            actions={buttons}
            qrOpen={qrOpen}
            overflowOpen={overflowOpen}
            setOverflowOpen={setOverflowOpen}
          />
        )}
      </header>
      {/* The dialog stays mounted when its trigger moves into or out of overflow. */}
      {available?.renderExport({ open: exportOpen, onClose: () => setExportOpen(false) })}
    </>
  );
}
