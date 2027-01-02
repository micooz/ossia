import { DrawingLayer } from '@ossia/viewer/components/DrawingLayer.tsx';
import { useRef } from 'react';

import { messageKey, useI18n } from '../i18n.ts';
import type { useMarks } from '../marks/useMarks.ts';

/** The desktop copy remains live until a user explicitly restores a local variant. */
export function MarkStatus({ state }: { state: ReturnType<typeof useMarks> }) {
  const { t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const { view, error, failed, saving, checked } = state;
  if (!view) return <span role="alert">{t('marksFailed')}</span>;
  const conflict = view.conflicts[0];
  const problem = messageKey(error);
  function status() {
    if (failed) return t('marksUnsaved');
    if (saving) return t('marksSaving');
    if (!view?.syncable) return t('marksLocal');
    if (error && problem !== 'unavailable') {
      if (problem === 'sourceChanged' || problem === 'versionChanged' || problem === 'incompatible')
        return t(problem);
      return t(view.pending && error === 'rejected' ? 'marksRejected' : 'marksRetry');
    }
    if (view.pending) return t('marksPending');
    if (conflict) return null;
    if (error) return t('marksLocal');
    return t(checked ? 'marksSynced' : 'marksChecking');
  }
  if (!failed && !saving && !error && !view.pending && !conflict) return null;
  return (
    <>
      <span className="mark-status" role={failed ? 'alert' : undefined}>
        {status()}
        {(failed || (!!error && view.syncable && problem !== 'versionChanged')) && (
          <button type="button" onClick={state.retry}>
            {t(failed ? 'retrySave' : 'retrySync')}
          </button>
        )}
        {conflict && (
          <button
            type="button"
            disabled={saving || failed}
            onClick={() => dialog.current?.showModal()}
          >
            {t('marksConflict', { count: view.conflicts.length })}
          </button>
        )}
      </span>
      {conflict && (
        <dialog ref={dialog} className="mark-review" aria-labelledby="mark-title">
          <h2 id="mark-title">
            {conflict.kind === 'drawing'
              ? t('inkConflict', { page: conflict.page })
              : t('noteConflict')}
          </h2>
          <p>{t('reviewHint')}</p>
          {(['local', 'remote'] as const).map((side) => (
            <section key={side}>
              <h3>{t(side === 'local' ? 'localVersion' : 'remoteVersion')}</h3>
              {conflict.kind === 'annotation' ? (
                <p dir="auto">{conflict[side]?.text ?? t('deleted')}</p>
              ) : conflict[side].length ? (
                <div className="ink-preview">
                  <DrawingLayer strokes={conflict[side]} page={conflict.page} aspect={1.4} />
                </div>
              ) : (
                <p>{t('deleted')}</p>
              )}
            </section>
          ))}
          <footer>
            <button onClick={() => dialog.current?.close()}>{t('later')}</button>
            {[false, true].map((local) => (
              <button
                key={String(local)}
                onClick={() => {
                  dialog.current?.close();
                  state.resolve(conflict.id, local);
                }}
              >
                {t(
                  !local
                    ? 'keepCurrent'
                    : conflict.kind === 'annotation' && !conflict.local
                      ? 'useDeletion'
                      : 'useLocal',
                )}
              </button>
            ))}
          </footer>
        </dialog>
      )}
    </>
  );
}
