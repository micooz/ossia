import { ScoreNotice } from '@ossia/viewer/components/ScoreFeedback.tsx';
import { translate } from '@ossia/viewer/i18n.tsx';
import { soundNames, soundReasons } from '@ossia/viewer/sounds.ts';
import { Check, CheckCheck, CircleAlert, Clock3 } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';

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

export function OfflineStatus({ entry, progress }: { entry: Entry; progress?: [number, number] }) {
  const { t } = useI18n();
  const state = entry.offline?.state ?? 'readable';
  return (
    <span className="offline-label" data-state={state}>
      <OfflineIcon entry={entry} />
      {t(state === 'preparing' && !progress ? 'pending' : state)}
      {state === 'preparing' && progress && progress[1] > 0 && (
        <span>
          {progress[0]} / {progress[1]}
        </span>
      )}
    </span>
  );
}

/** Show only problems and pending decisions above the page. */
export function ReaderNotice({
  entry,
  update,
  children,
}: {
  entry: Entry;
  update?: UpdateStatus;
  children: ReactNode;
}) {
  const { language, t } = useI18n();
  const issues = entry.offline?.issues ?? [];
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    if (update !== 'updated') return;
    const timer = window.setTimeout(() => setSeen(true), 4500);
    return () => window.clearTimeout(timer);
  }, [update]);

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
  const tips = issues.map(detail);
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
  if (entry.offline?.state === 'damaged') tips.push(t('corrupt'));
  if (update && (update !== 'updated' || !seen)) {
    tips.push(
      t(
        update === 'unavailable'
          ? entry.kind === 'private'
            ? 'offlinePrivate'
            : 'offlinePublic'
          : update,
      ),
    );
  }
  return (
    <ScoreNotice
      className="offline-status"
      transient={(update === 'updated' && !issues.length) || undefined}
    >
      {children}
      {tips.length > 0 && <span className="offline-detail">{[...new Set(tips)].join(' ')}</span>}
    </ScoreNotice>
  );
}
