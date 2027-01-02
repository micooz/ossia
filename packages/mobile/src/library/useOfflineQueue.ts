import { Channel, invoke } from '@tauri-apps/api/core';
import { useEffect, useEffectEvent, useRef, useState } from 'react';

import { nativeLibrary, type Entry } from '../bridge.ts';
import { messageKey } from '../i18n.ts';
import { useForeground } from '../useForeground.ts';
import { sourceId } from './editions.ts';
import type { useLibrary } from './useLibrary.ts';

/** Keep at most one history render active. Deduplicate by current score, even across foreground events. */
export function useOfflineQueue(library: ReturnType<typeof useLibrary>) {
  const jobs = useRef(new Map<string, Promise<void>>());
  const queue = useRef<{ id: string; run: () => Promise<void> }[]>([]);
  const running = useRef(false);
  const [progress, setProgress] = useState<Record<string, [number, number]>>({});
  const [errors, setErrors] = useState<Record<string, ReturnType<typeof messageKey>>>({});

  async function drain() {
    if (running.current) return;
    running.current = true;
    try {
      while (!document.hidden && queue.current.length) await queue.current.shift()!.run();
    } finally {
      running.current = false;
    }
  }
  function schedule(id: string, priority = false): Promise<void> {
    const current = jobs.current.get(id);
    if (current) {
      const i = queue.current.findIndex((job) => job.id === id);
      if (priority && i > 0) queue.current.unshift(...queue.current.splice(i, 1));
      void drain();
      return current;
    }
    let finish: () => void;
    let fail: (reason: unknown) => void;
    const result = new Promise<void>((resolve, reject) => {
      finish = resolve;
      fail = reject;
    });
    jobs.current.set(id, result);
    const update = (value: [number, number]) => {
      // A native channel can deliver its last event after the command has resolved.
      if (jobs.current.get(id) === result) setProgress((all) => ({ ...all, [id]: value }));
    };
    const run = async () => {
      try {
        update([0, 0]);
        setErrors((all) => {
          const next = { ...all };
          delete next[id];
          return next;
        });
        await invoke('sync_score', { id, progress: new Channel<[number, number]>(update) });
        finish();
      } catch (reason) {
        setErrors((all) => ({ ...all, [id]: messageKey(reason) }));
        fail(reason);
      } finally {
        jobs.current.delete(id);
        setProgress((all) => {
          const next = { ...all };
          delete next[id];
          return next;
        });
        await library.refresh();
      }
    };
    queue.current[priority ? 'unshift' : 'push']({ id, run });
    void drain();
    return result;
  }

  function syncAll(source?: string) {
    if (!nativeLibrary) return;
    for (const entry of library.entries ?? []) {
      if (
        entry.archived ||
        (!entry.libraryId && entry.kind === 'private') ||
        (source && sourceId(entry) !== source)
      )
        continue;
      background(entry);
    }
    void drain();
  }
  function background(entry: Entry, priority = false) {
    void schedule(entry.id, priority).catch(() => {
      /* Failures stay on the affected row. */
    });
  }
  const ready = library.entries !== null;
  const start = useEffectEvent(() => syncAll());
  useEffect(() => {
    if (ready) start();
  }, [ready]);
  useForeground(() => syncAll());
  return { schedule, background, syncAll, progress, errors };
}
