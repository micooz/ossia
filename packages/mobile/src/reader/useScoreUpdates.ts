import { useRef, useState } from 'react';

import { nativeLibrary, refreshScore, type Entry, type Opened } from '../bridge.ts';
import { messageKey } from '../i18n.ts';
import { useForeground } from '../useForeground.ts';

/** Notices apply to the displayed edition, independently of its offline capabilities. */
export type UpdateStatus =
  | ReturnType<typeof messageKey>
  | 'cached'
  | 'refreshing'
  | 'current'
  | 'updated';

type Notice = { savedAt: number; status?: UpdateStatus };

/** Check only the selected score. Finishing a check never replaces the active reader. */
export function useScoreUpdates(score: Opened | null, busy: boolean, refresh: () => Promise<void>) {
  const pending = useRef(new Map<string, Entry>());
  const [notices, setNotices] = useState<Record<string, Notice>>({});
  const item = score && notices[score.entry.id];
  const notice = item && item.savedAt === score?.entry.savedAt ? item : undefined;

  function report({ id, savedAt }: Entry, status?: UpdateStatus) {
    setNotices((all) => ({ ...all, [id]: { savedAt, status } }));
  }

  function reset({ entry, cached }: Opened) {
    pending.current.delete(entry.id);
    report(entry, cached ? 'cached' : undefined);
  }

  async function check(entry: Entry, manual = false) {
    const { id, savedAt } = entry;
    if (pending.current.get(id)?.savedAt === savedAt) return;
    pending.current.set(id, entry);
    report(entry, 'refreshing');
    try {
      const result = await refreshScore(id);
      if (pending.current.get(id) !== entry) return;
      if (result.updated) {
        // A late update may have added an archive after returning to the library.
        await refresh();
      }
      report(entry, result.updated ? 'updated' : manual ? 'current' : undefined);
    } catch (error) {
      if (pending.current.get(id) !== entry) return;
      const key = messageKey(error);
      // A disconnected source is normal during offline practice.
      report(entry, !manual && key === 'unavailable' ? undefined : key);
    } finally {
      if (pending.current.get(id) === entry) pending.current.delete(id);
    }
  }

  useForeground(() => {
    if (
      nativeLibrary ||
      !score ||
      score.entry.archived ||
      busy ||
      document.hidden ||
      notice?.status === 'updated'
    )
      return;
    if (score.entry.offline?.state !== 'preparing') void check(score.entry);
  });
  return { notice, check, report, reset };
}
