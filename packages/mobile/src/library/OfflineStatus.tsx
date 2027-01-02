import { Button } from '@ossia/viewer/components/ui/button.tsx';
import { translate } from '@ossia/viewer/i18n.tsx';
import { soundNames, soundReasons } from '@ossia/viewer/sounds.ts';
import { Check, CheckCheck, CircleAlert, Clock3 } from 'lucide-react';

import type { Entry, Issue } from '../bridge.ts';
import { useI18n } from '../i18n.ts';
import type { UpdateStatus } from '../reader/useScoreUpdates.ts';

/** Use identical indicators on the selected score and each saved edition. */
export function OfflineIcon({ entry }: { entry: Entry }) {
  const { t } = useI18n();
  const state = entry.offline?.state ?? 'readable';
  const Icon = { playable: CheckCheck, readable: Check, preparing: Clock3, damaged: CircleAlert }[
    state
  ];
  return <Icon className="offline-icon" size={16} aria-label={t(state)} />;
}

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
      <OfflineIcon entry={entry} />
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
  if (update && !checking && update !== 'current') {
    if (update === 'unavailable')
      tips.push(t(entry.kind === 'private' ? 'offlinePrivate' : 'offlinePublic'));
    else tips.push(t(update));
  }
  const retry = update && !checking && update !== 'current';
  const canPrepare = !ready && !downloading;
  const showAction =
    !entry.archived &&
    update !== 'updated' &&
    update !== 'unverified' &&
    (ready ? retry : canPrepare);
  function action() {
    if (checking) return t('refreshing');
    if (busy) return t('opening');
    if (ready) return t('retryUpdate');
    return retry || issues.length ? t('retryDownload') : t('prepare');
  }

  return (
    <div
      className="offline-status"
      data-notice={tips.length || showAction || undefined}
      data-updated={update === 'updated' || undefined}
    >
      <div role="status">
        {!ready && labelNode}
        {children}
        {tips.length > 0 && <span className="offline-detail">{tips.join(' ')}</span>}
      </div>
      {showAction && (
        <Button variant="ghost" disabled={busy || checking} onClick={ready ? onCheck : onPrepare}>
          {action()}
        </Button>
      )}
    </div>
  );
}
