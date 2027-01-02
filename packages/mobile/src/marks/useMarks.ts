import type { DrawingController } from '@ossia/viewer/overlays.ts';
import type { ScoreMarks, SelectionAnnotation } from '@ossia/viewer/protocol';
import { useEffect, useEffectEvent, useRef, useState } from 'react';

import { saveMarks, syncMarks, type Opened } from '../bridge.ts';
import { useForeground } from '../useForeground.ts';

const empty: ScoreMarks = { annotations: [], strokes: [] };

/** Keep writing locally during a network request. Only durable generations
 * can replace the optimistic view, and only after the last edit settles. */
export function useMarks(score: Opened) {
  const key = score.entry.markKey;
  const durable = useRef(score.marks);
  const current = useRef(score.marks?.marks ?? empty);
  const [view, setView] = useState(score.marks);
  const [marks, setMarks] = useState(current.current);
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const busy = useRef(false);
  const writing = useRef(false);
  const dirty = useRef(false);
  const resolution = useRef<{ id: string; local: boolean } | undefined>(undefined);
  const timer = useRef<number | undefined>(undefined);

  function publish() {
    const value = durable.current;
    if (!value || dirty.current || writing.current) return;
    setView(value);
    current.current = value.marks;
    setMarks(value.marks);
  }

  async function sync() {
    if (
      !key ||
      dirty.current ||
      writing.current ||
      !durable.current?.syncable ||
      busy.current ||
      document.hidden
    )
      return;
    busy.current = true;
    try {
      const result = await syncMarks(key);
      if (result.generation >= durable.current.generation) {
        durable.current = result;
        // An active text editor still refers to the displayed baseline.
        // Let saveMarks merge that edit or the next poll refresh a cancelled edit.
        if (!document.querySelector('.score-annotation-editor')) publish();
      }
      setError(result.error);
    } catch (reason) {
      setError(reason);
    } finally {
      busy.current = false;
    }
  }

  // A failed local edit must reach the journal before pulling remote changes.
  useForeground(() => {
    if (dirty.current) void flush();
    else void sync();
  });
  const reconnect = useEffectEvent(() => void sync());
  useEffect(() => {
    if (!score.marks?.syncable) return;
    const resume = () => reconnect();
    resume();
    const poll = window.setInterval(resume, 15000);
    return () => {
      window.clearInterval(poll);
      window.clearTimeout(timer.current);
    };
  }, [score.marks?.syncable]);

  // A pull can arrive before the first write completes. Retain the actual
  // starting view of queued edits rather than applying a clear to new ink.
  const previous = useRef<ScoreMarks | undefined>(undefined);
  async function flush() {
    if (!key || writing.current) return;
    writing.current = true;
    setSaving(true);

    try {
      while (dirty.current && previous.current) {
        dirty.current = false;
        const next = current.current;
        const result = await saveMarks(key, previous.current, next, resolution.current);
        previous.current = dirty.current ? next : undefined;
        resolution.current = undefined;
        if (!durable.current || result.generation >= durable.current.generation)
          durable.current = result;
      }
      setFailed(false);
      window.clearTimeout(timer.current);
      if (durable.current?.pending) timer.current = window.setTimeout(() => void sync(), 600);
    } catch {
      dirty.current = true;
      setFailed(true);
    } finally {
      writing.current = false;
      setSaving(false);
      publish();
    }
  }

  // Retry transient write failures once. Further attempts follow edits or foreground events.
  const retryWrite = useEffectEvent(() => {
    if (dirty.current && !document.hidden) void flush();
  });
  useEffect(() => {
    if (!failed) return;
    const retry = window.setTimeout(retryWrite, 2000);
    return () => window.clearTimeout(retry);
  }, [failed]);

  function edit(next: ScoreMarks, choice?: { id: string; local: boolean }) {
    previous.current ??= current.current;
    resolution.current = choice;
    dirty.current = true;
    current.current = next;
    setMarks(next);
    void flush();
  }
  const controller: DrawingController = {
    ready: !!view,
    drawing: { strokes: marks.strokes, revision: view?.generation ?? 0 },
    edit(update) {
      edit({ ...current.current, strokes: update(current.current.strokes) });
    },
  };
  return {
    controller,
    view,
    marks,
    saving,
    failed,
    error,
    annotate: (annotations: SelectionAnnotation[]) => {
      if (!score.entry.archived) edit({ ...current.current, annotations });
    },
    resolve: (id: string, local: boolean) => edit(current.current, { id, local }),
  };
}
