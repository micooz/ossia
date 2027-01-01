import type { StoredScoreView } from '@ossia/viewer/hooks/useScoreViewMemory.ts';
import type { ScoreMemoryStore } from '@ossia/viewer/scoreMemory.ts';
import { minimapKey } from '@ossia/viewer/utils/appearanceMemory.ts';
import type { TempoPreferences } from '@ossia/viewer/utils/tempoMemory.ts';
import { readTempo } from '@ossia/viewer/utils/tempoMemory.ts';
import { useEffect, useState } from 'react';

import type { SelectionAnnotation } from '../../generated/protocol.ts';
import type { Api } from '../utils/api.ts';
import { deviceMemory, practiceTempo, readingPosition } from '../utils/deviceMemory.ts';

export type LibraryMemory = {
  tempo?: Partial<TempoPreferences>;
  minimap?: boolean;
  loop?: unknown;
  view?: Partial<StoredScoreView>;
  annotations?: SelectionAnnotation[] | null;
};

function keys(id: string, version: string | null) {
  const scope = id + ':' + (version ?? 'draft');
  return {
    tempo: 'ossia:tempo:v1:' + id,
    minimap: minimapKey(id)!,
    loop: 'ossia:loop:v1:' + scope,
    view: 'ossia:score-view:v2:' + scope,
  };
}

const fields = ['tempo', 'minimap', 'loop', 'view'] as const;

/** A corrupt legacy key must not block unrelated migrations. Explicit null is a tombstone. */
export function legacyMemory(
  id: string,
  version: string | null,
  sourceHash: string,
  stored: LibraryMemory,
) {
  const names = keys(id, version);
  const seed: LibraryMemory = {};
  for (const kind of fields) {
    if (kind === 'minimap' || kind in stored) continue;
    try {
      const raw = localStorage.getItem(names[kind]);
      if (raw === null) continue;
      const data = JSON.parse(raw);
      if (kind === 'tempo' && data && typeof data === 'object' && !Array.isArray(data)) {
        const tempo = readTempo(id);
        if ((tempo.bpm ?? 0) <= 10000 && tempo.accents.length <= 255)
          seed.tempo = practiceTempo(tempo);
      }
      if (
        kind === 'view' &&
        data &&
        typeof data === 'object' &&
        !Array.isArray(data) &&
        [data.x, data.y].every((n) => n == null || (Number.isFinite(n) && Math.abs(n) <= 1e10))
      )
        seed.view = readingPosition({
          layout: data.layout === 'horizontal' ? 'horizontal' : 'vertical',
          zoom: Number.isFinite(data.zoom) ? Math.max(1, Math.min(400, data.zoom)) : 100,
          x: Number.isFinite(data.x) ? data.x : 0,
          y: Number.isFinite(data.y) ? data.y : 0,
        });
      if (
        kind === 'loop' &&
        data?.sourceHash === sourceHash &&
        typeof data.active === 'boolean' &&
        [data.first, data.last].every(
          (a) =>
            Array.isArray(a) &&
            a.length === 3 &&
            a.every((n) => Number.isSafeInteger(n) && n >= 0 && n <= 4294967295),
        ) &&
        [data.staffIndex, data.staffEnd].every(
          (n) => n == null || (Number.isSafeInteger(n) && n >= 0),
        )
      )
        seed.loop = data;
    } catch {
      // Private browsing and malformed records should not disable library memory.
    }
  }
  return seed;
}

interface Loaded {
  key: string;
  store: ScoreMemoryStore;
  memory: LibraryMemory;
  pendingPosition?: Partial<StoredScoreView>;
}

/** Restore the render-bound snapshot before mounting the score canvas. */
export function useLibraryMemory(
  api: Api,
  id: string | undefined,
  version: string | null,
  render: string | undefined,
  sourceHash: string | undefined,
  onError: (error: unknown) => void,
) {
  const key = id + ':' + version + ':' + render;
  const [loaded, setLoaded] = useState<Loaded>();
  useEffect(() => {
    if (!id || !render || !sourceHash) return;
    const path = version ? render + '?version=' + version : render;
    const names = keys(id, version);
    let writes = Promise.resolve();
    let live = true;
    let generation = 0;
    let initialized = false;
    function publish(saved: LibraryMemory) {
      if (!live) return;
      const device = deviceMemory(names, saved);
      const current = { ...saved, tempo: device.tempo, view: device.view, minimap: device.minimap };
      const store: ScoreMemoryStore = {
        getItem(name) {
          const kind = fields.find((k) => names[k] === name);
          return kind ? (JSON.stringify(current[kind]) ?? null) : null;
        },
        setItem(name, raw) {
          const field = fields.find((k) => names[k] === name);
          if (!field || raw === JSON.stringify(current[field])) return;
          const value = JSON.parse(raw);
          const previous = current.view;
          current[field] = value;
          if (field === 'minimap') return device.saveMinimap(value);
          let patch: LibraryMemory;
          if (field === 'tempo') {
            const tempo = device.saveTempo(value);
            if (JSON.stringify(tempo) === JSON.stringify(lastTempo)) return;
            lastTempo = tempo;
            patch = { tempo };
          } else if (field === 'view') {
            const view = device.saveView(value);
            if (
              ((previous?.x ?? 0) === value.x && (previous?.y ?? 0) === value.y) ||
              // The first fitted view can already include a pan made while the sheet loaded.
              (previous && previous.layout !== value.layout) ||
              (view.x === lastPosition?.x && view.y === lastPosition?.y)
            )
              return;
            lastPosition = view;
            patch = { view };
          } else {
            patch = { loop: value };
          }
          writes = writes.then(async () => {
            try {
              await api.saveMemory(id!, path, patch);
            } catch (error) {
              if (live) onError(error);
            }
          });
        },
      };
      let lastPosition = device.pendingPosition;
      let lastTempo = practiceTempo(readTempo(id, store));
      initialized = true;
      setLoaded({ store, key, memory: saved, pendingPosition: device.pendingPosition });
    }
    async function load() {
      const order = ++generation;
      let saved: LibraryMemory;
      try {
        saved = await api.memory(id!, path);
      } catch (error) {
        if (!live || order !== generation) return;
        onError(error);
        if (!initialized) publish({});
        return;
      }
      if (!live || order !== generation) return;
      // A refresh can supersede the first read. The winning read must still initialize.
      if (!initialized) {
        const seed = legacyMemory(id!, version, sourceHash!, saved);
        if (Object.keys(seed).length) {
          try {
            saved = { ...saved, ...(await api.saveMemory(id!, path, seed, true)) };
          } catch (error) {
            if (live && order === generation) onError(error);
          }
        }
      }
      if (!live || order !== generation) return;
      if (!initialized) return publish(saved);
      // Keep the store identity stable. Replacing it resets playback, loops and the viewport.
      setLoaded((previous) => {
        if (
          previous?.key !== key ||
          JSON.stringify(previous.memory.annotations) === JSON.stringify(saved.annotations)
        )
          return previous;
        return { ...previous, memory: { ...previous.memory, annotations: saved.annotations } };
      });
    }
    function refresh(event: Event) {
      const change = (event as CustomEvent<{ documentId: string; clientId?: string }>).detail;
      if (change.documentId !== id || change.clientId === api.clientId) return;
      void load();
    }
    window.addEventListener('ossia-memory-changed', refresh);
    void load();
    return () => {
      live = false;
      window.removeEventListener('ossia-memory-changed', refresh);
    };
  }, [api, id, render, version, sourceHash, key, onError]);
  return loaded?.key === key ? loaded : null;
}
