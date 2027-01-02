import { useRef, useState } from 'react';

import { refreshScore, type Entry, type Opened } from '../bridge.ts';
import { messageKey } from '../i18n.ts';

/** Notices apply to the displayed edition, independently of its offline capabilities. */
export type UpdateStatus = ReturnType<typeof messageKey> | 'cached' | 'updated';

type Notice = { savedAt: number; status?: UpdateStatus };

/** Check only the selected score. Finishing a check never replaces the active reader. */
export function useScoreUpdates(score: Opened | null, refresh: () => Promise<void>) {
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

  async function check(entry: Entry) {
    const { id, savedAt } = entry;
    if (pending.current.get(id)?.savedAt === savedAt) return;
    pending.current.set(id, entry);
    try {
      const result = await refreshScore(id);
      if (pending.current.get(id) !== entry) return;
      if (result.updated) {
        // A late update may have added an archive after returning to the library.
        await refresh();
      }
      report(entry, result.updated ? 'updated' : undefined);
    } catch (error) {
      if (pending.current.get(id) !== entry) return;
      const key = messageKey(error);
      // A disconnected source is normal during offline practice.
      report(entry, key === 'unavailable' ? undefined : key);
    } finally {
      if (pending.current.get(id) === entry) pending.current.delete(id);
    }
  }

  return { notice, check, report, reset };
}
