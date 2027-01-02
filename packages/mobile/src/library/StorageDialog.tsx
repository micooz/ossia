import { Button } from '@ossia/viewer/components/ui/button.tsx';
import { useLayoutEffect, useRef, useState } from 'react';

import { cleanStorage, type Entry } from '../bridge.ts';
import { messageKey, useI18n } from '../i18n.ts';

/** Remove the confirmed revision and format the space reclaimed on this device. */
export async function reclaimStorage(target: Entry | null, language: string) {
  const bytes = await cleanStorage(target);
  const size = new Intl.NumberFormat(language, {
    style: 'unit',
    unit: bytes >= 1e6 ? 'megabyte' : bytes >= 1e3 ? 'kilobyte' : 'byte',
    maximumFractionDigits: 2,
  }).format(bytes >= 1e6 ? bytes / 1e6 : bytes >= 1e3 ? bytes / 1e3 : bytes);
  return size;
}

/** Confirm one specific saved revision, or clear only unreferenced files. */
export function StorageDialog({
  target,
  refresh,
  finish,
}: {
  target: Entry | null;
  refresh: () => Promise<void>;
  finish: (result: string) => void;
}) {
  const { language, t } = useI18n();
  const ref = useRef<HTMLDialogElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useLayoutEffect(() => {
    ref.current?.showModal();
  }, []);
  const action = target ? t('remove') : t('clean');
  async function confirm() {
    setBusy(true);
    try {
      const size = await reclaimStorage(target, language);
      await refresh();
      finish(t('freed', { size }));
    } catch (reason) {
      await refresh();
      setError(t(reason === 'versionChanged' ? 'stale' : messageKey(reason)));
      setBusy(false);
    }
  }
  return (
    <dialog
      ref={ref}
      aria-labelledby="storage-title"
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) finish('');
      }}
    >
      <h2 id="storage-title">{action}</h2>
      <p>
        {target
          ? t('removeHint', { title: language === 'zh-CN' ? target.title.zh : target.title.en })
          : t('cleanHint')}
      </p>
      {target && (
        <p>
          {target.kind === 'public' ? t('public') : new URL(target.url).host} ·{' '}
          {new Date(target.savedAt).toLocaleString(language)}
        </p>
      )}
      {error && <p role="alert">{error}</p>}
      <footer>
        <Button variant="ghost" disabled={busy} onClick={() => finish('')}>
          {t('cancel')}
        </Button>
        <Button
          disabled={busy}
          className={target ? 'storage-remove' : 'library-primary'}
          onClick={confirm}
        >
          {action}
        </Button>
      </footer>
    </dialog>
  );
}
