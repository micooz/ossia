import { Button } from '@ossia/viewer/components/ui/button.tsx';
import { translate } from '@ossia/viewer/i18n.tsx';
import { soundNames, soundReasons } from '@ossia/viewer/sounds.ts';
import { CircleAlert, CircleCheck, Download, FileCheck2 } from 'lucide-react';

import type { Entry, Issue } from '../bridge.ts';
import { useI18n } from '../i18n.ts';
import type { UpdateStatus } from '../reader/useScoreUpdates.ts';

/** The same file check drives the row in the library and the open score. */
export function OfflineStatus({
  entry,
  progress,
  onPrepare,
  children,
  busy,
  update,
  onCheck,
}: {
  entry: Entry;
  progress?: [number, number];
  onPrepare?: () => void;
  children?: React.ReactNode;
  busy?: boolean;
  update?: UpdateStatus;
  onCheck?: () => void;
}) {
  const { language, t } = useI18n();
  const { state, issues } = entry.offline ?? { state: 'readable', issues: [] };
  const Icon = {
    playable: CircleCheck,
    readable: FileCheck2,
    damaged: CircleAlert,
    preparing: Download,
  }[state];
  const downloading = state === 'preparing';
  const ready = state === 'playable';
  const label = downloading && !progress && !onPrepare ? t('pending') : t(state);

  function detail({ instrument, reason }: Issue) {
    if (reason === 'noSpace') return t('noSpace');
    if (reason === 'storage') return t('audioStorage');
    if (reason === 'timeline') return t('timeline');
    if (reason === 'interrupted') return t('audioInterrupted');
    if (!instrument) return t('audioDamaged');
    return (
      translate(language, soundNames[instrument]) +
      ' · ' +
      translate(language, soundReasons[reason])
    );
  }
  const labelNode = (
    <span className="offline-label" data-state={state}>
      <Icon size={15} aria-hidden />
      {label}
      {downloading && progress && progress[1] > 0 && (
        <span>
          {progress[0]} / {progress[1]}
        </span>
      )}
    </span>
  );
  if (!onPrepare) return labelNode;
  const checking = update === 'refreshing';
  const tips = [...new Set(issues.map(detail))];
  if (
    entry.kind === 'private' &&
    issues.some(
      (issue) =>
        issue.instrument &&
        (issue.reason === 'disabled' || issue.reason === 'missing' || issue.reason === 'damaged'),
    )
  ) {
    tips.push(t('fixSounds'));
  }
  if (update && !checking) {
    if (update === 'unavailable')
      tips.push(t(entry.kind === 'private' ? 'offlinePrivate' : 'offlinePublic'));
    else tips.push(t(update));
  }
  function action() {
    if (checking) return t('refreshing');
    if (busy) return t('opening');
    if (update && update !== 'current') return t(ready ? 'retryUpdate' : 'retryDownload');
    if (ready) return t('checkUpdate');
    return issues.length ? t('retryDownload') : t('prepare');
  }

  return (
    <div className="offline-status">
      <div role="status">
        {labelNode}
        {children}
        {tips.length > 0 && <span className="offline-detail">{tips.join(' ')}</span>}
      </div>
      {!entry.archived && !downloading && update !== 'updated' && update !== 'unverified' && (
        <Button variant="ghost" disabled={busy || checking} onClick={ready ? onCheck : onPrepare}>
          {action()}
        </Button>
      )}
    </div>
  );
}
