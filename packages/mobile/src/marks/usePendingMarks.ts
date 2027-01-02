import { useRef, useEffect, type Dispatch, type SetStateAction } from 'react';

import { syncMarks, type Entry } from '../bridge.ts';
import { useForeground } from '../useForeground.ts';

/** Retry queued uploads for closed scores. The reader owns the open journal. */
export function usePendingMarks(
  entries: Entry[] | null,
  activeKey: string | undefined,
  setEntries: Dispatch<SetStateAction<Entry[] | null>>,
) {
  const current = useRef<(() => Promise<void>) | undefined>(undefined);
  useForeground(() => void current.current?.());
  // Retry closed scores too, including after a cold start in the library.
  useEffect(() => {
    const pending = entries?.filter(
      (item) => item.markKey && item.markKey !== activeKey && item.marksPending,
    );
    if (!pending?.length) return;
    let active = true;
    current.current = resume;
    let running = false;
    async function resume() {
      if (document.hidden || running) return;
      running = true;
      for (const item of pending ?? []) {
        if (!active || !item.markKey || document.hidden) break;
        try {
          const result = await syncMarks(item.markKey);
          if (active && !result.pending)
            setEntries(
              (items) =>
                items?.map((entry) =>
                  entry.markKey === item.markKey
                    ? {
                        ...entry,
                        markStatus: result.status,
                        marksPending: false,
                        protected: result.status === 'conflict',
                      }
                    : entry,
                ) ?? null,
            );
        } catch {
          // A disconnected source stays pending until the next foreground retry.
        }
      }
      running = false;
    }
    void resume();
    const timer = window.setInterval(resume, 30000);

    return () => {
      active = false;
      window.clearInterval(timer);
      current.current = undefined;
    };
  }, [entries, activeKey, setEntries]);
}
