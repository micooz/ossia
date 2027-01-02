import { Button } from '@ossia/viewer/components/ui/button.tsx';
import { useRef, useState } from 'react';

import type { Entry } from '../bridge.ts';
import { messageKey, useI18n } from '../i18n.ts';

/** Retain a retryable scan in memory only. Never display arbitrary QR content. */
export function useImportDialog() {
  const { t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const [failure, setFailure] = useState<{
    error: ReturnType<typeof messageKey>;
    target?: Entry | string;
    repair: boolean;
  }>();

  function failed(reason: unknown, target?: Entry | string, reconnect = false) {
    const error = messageKey(reason);
    const saved = typeof target === 'object';
    const retryable = saved || ['unavailable', 'storage', 'noSpace', 'incomplete'].includes(error);
    setFailure({
      error,
      target: retryable ? target : undefined,
      repair: saved && (reconnect || error === 'corrupt'),
    });
    if (!dialog.current?.open) dialog.current?.showModal();
  }
  const reset = () => setFailure(undefined);
  return {
    dialog,
    failed,
    reset,
    repair: failure?.repair ?? false,
    target: failure?.target,
    error: failure ? t(failure.error) : null,
  };
}

/** Show a scan or open error and allow an explicit retry when appropriate. */
export function ImportDialog({
  form,
  open,
  busy,
}: {
  form: ReturnType<typeof useImportDialog>;
  open: (target: string | Entry, repair: boolean) => Promise<void>;
  busy: boolean;
}) {
  const { t, language } = useI18n();
  const { dialog, repair, target, error } = form;
  return (
    <dialog
      aria-labelledby="library-dialog-title"
      ref={dialog}
      onCancel={(event) => {
        if (busy) event.preventDefault();
      }}
      onClose={form.reset}
    >
      <h2 id="library-dialog-title">{t('failed')}</h2>
      {typeof target === 'object' && (
        <p>{language === 'zh-CN' ? target.title.zh : target.title.en}</p>
      )}
      {error && <p role="alert">{error}</p>}
      <footer>
        <Button variant="ghost" disabled={busy} onClick={() => dialog.current?.close()}>
          {t('cancel')}
        </Button>
        {target && (
          <Button
            className="library-primary"
            disabled={busy}
            onClick={() => void open(target, repair)}
          >
            {t(busy ? 'opening' : repair ? 'repair' : 'retry')}
          </Button>
        )}
      </footer>
    </dialog>
  );
}
