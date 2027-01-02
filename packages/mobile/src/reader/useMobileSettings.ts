import type { ScoreSettingChange } from '@ossia/viewer/components/ScoreSettingsPanel.tsx';
import type { ScoreSettings } from '@ossia/viewer/protocol';
import { useRef, useState } from 'react';

import { saveSound, type Opened } from '../bridge.ts';
import { useI18n } from '../i18n.ts';

/** Keep the audible settings unchanged until native storage has published every sample. */
export function useMobileSettings(score: Opened) {
  const { t } = useI18n();
  const [settings, setSettings] = useState<ScoreSettings>(
    score.settings ?? { revision: 0, instruments: {} },
  );
  const [error, setError] = useState<string | null>(null);
  const [progress, setProgress] = useState<[number, number] | null>(null);
  const saving = useRef(false);

  async function save(change: ScoreSettingChange) {
    if (saving.current) return;
    saving.current = true;
    setError(null);
    try {
      const next = await saveSound(
        score.edition,
        'partId' in change ? { instrument: change } : { reverb: change.reverb ?? null },
        setProgress,
      );
      setSettings(next);
    } catch (cause) {
      switch (cause) {
        case 'soundMissing':
        case 'soundDisabled':
        case 'sourceChanged':
        case 'unverified':
        case 'incompatible':
        case 'storage':
        case 'noSpace':
          setError(t(cause));
          break;
        case 'interrupted':
        case 'unavailable':
          setError(t(score.entry.kind === 'public' ? 'offlinePublic' : 'offlinePrivate'));
          break;
        case 'versionChanged':
          setError(t('soundVersionChanged'));
          break;
        default:
          setError(t('audioDamaged'));
      }
    } finally {
      saving.current = false;
      setProgress(null);
    }
  }
  return { settings, save, progress, error };
}
