import { useRef, useState, type Dispatch, type SetStateAction } from 'react';

import { prepareScore, type Entry, type Opened, type Offline } from '../bridge.ts';
import { messageKey } from '../i18n.ts';
import type { useScoreUpdates } from '../reader/useScoreUpdates.ts';

/** Keep edition-specific downloads running when the reader closes. */
export function usePlaybackPreparation(
  setEntries: Dispatch<SetStateAction<Entry[] | null>>,
  setScore: Dispatch<SetStateAction<Opened | null>>,
  report: ReturnType<typeof useScoreUpdates>['report'],
) {
  const [progress, setProgress] = useState<Record<string, [number, number]>>({});
  const jobs = useRef(new Map<string, string>());
  // Downloads outlive the reader. Only the matching edition may publish
  // progress or enable playback if another score was opened meanwhile.
  async function prepare(entry: Entry, edition: string) {
    const { id } = entry;
    if (jobs.current.get(id) === edition) return;
    jobs.current.set(id, edition);
    const preparing: Offline = { state: 'preparing', issues: [] };
    function publish(offline: Offline) {
      setEntries(
        (items) =>
          items?.map((item) =>
            item.id === id && item.savedAt === entry.savedAt ? { ...item, offline } : item,
          ) ?? null,
      );
      setScore((current) =>
        current?.edition === edition
          ? { ...current, entry: { ...current.entry, offline } }
          : current,
      );
    }
    report(entry);
    publish(preparing);
    const update = (value: [number, number]) => {
      if (jobs.current.get(id) === edition) setProgress((all) => ({ ...all, [id]: value }));
    };
    update([0, 0]);
    let offline: Offline | undefined;
    try {
      offline = await prepareScore(edition, update);
    } catch (reason) {
      if (jobs.current.get(id) !== edition) return;
      report(entry, messageKey(reason));
    }
    if (jobs.current.get(id) !== edition) return;
    jobs.current.delete(id);
    setProgress((all) => {
      const next = { ...all };
      delete next[id];
      return next;
    });
    publish(offline ?? { state: 'readable', issues: [] });
    return offline;
  }

  return { progress, prepare, isPreparing: (id: string) => jobs.current.has(id) };
}
