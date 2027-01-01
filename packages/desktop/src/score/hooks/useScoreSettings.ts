import type { ScoreSettingChange } from '@ossia/viewer/components/ScoreSettingsPanel.tsx';
import { useCallback, useEffect, useRef, useState } from 'react';

import type { ScoreSettings } from '../../generated/protocol.ts';
import type { Api } from '../utils/api.ts';

/** Loads and saves the settings shared by a score's versions. */
export function useScoreSettings(
  api: Api,
  documentId: string | undefined,
  onError: (error: unknown) => void,
) {
  const [loaded, setLoaded] = useState<{ documentId: string; settings: ScoreSettings } | null>(
    null,
  );
  const settings = loaded && loaded.documentId === documentId ? loaded.settings : null;
  const current = useRef<ScoreSettings | null>(null);
  const generation = useRef(0);
  const refreshing = useRef(0);
  useEffect(() => {
    const run = ++generation.current;
    current.current = null;
    setLoaded(null);
    if (!documentId) return;
    const refresh = () => {
      const request = ++refreshing.current;
      void api
        .scoreSettings(documentId)
        .then((value) => {
          if (run !== generation.current || request !== refreshing.current) return;
          if (current.current && value.revision < current.current.revision) return;
          current.current = value;
          setLoaded({ documentId, settings: value });
        })
        .catch(onError);
    };
    const changed = (event: Event) => {
      if ((event as CustomEvent<{ documentId: string }>).detail.documentId === documentId)
        refresh();
    };
    window.addEventListener('ossia-score-settings-changed', changed);
    refresh();
    return () => {
      generation.current++;
      window.removeEventListener('ossia-score-settings-changed', changed);
    };
  }, [api, documentId, onError]);

  const save = useCallback(
    async (change: ScoreSettingChange) => {
      if (!documentId || !current.current) return;
      const run = generation.current;
      const base = current.current;
      const next = { ...base };
      if ('reverb' in change) {
        if (change.reverb) next.reverb = change.reverb;
        else delete next.reverb;
      } else {
        next.instruments = { ...base.instruments };
        if (change.value === null) delete next.instruments[change.partId];
        else next.instruments[change.partId] = change.value;
      }
      try {
        const saved = await api.saveScoreSettings(documentId, next);
        if (run !== generation.current) return;
        if (current.current && saved.revision < current.current.revision) return;
        current.current = saved;
        setLoaded({ documentId, settings: saved });
      } catch (error) {
        if (run === generation.current) {
          const latest = await api.scoreSettings(documentId);
          if (
            run === generation.current &&
            (!current.current || latest.revision >= current.current.revision)
          ) {
            current.current = latest;
            setLoaded({ documentId, settings: latest });
          }
        }
        throw error;
      }
    },
    [api, documentId],
  );
  return { settings, save };
}
