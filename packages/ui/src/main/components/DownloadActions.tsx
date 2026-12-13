import type { MuscriptorModelStatus, SoundStatus } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { DeleteDownloadButton } from './DeleteDownloadButton.tsx';

/** Actions next to the enable switch for downloadable models and sounds.
 * The switch cancels a first download. Updates have their own cancel button
 * so the installed version can keep its current enable state. */
export function DownloadActions({
  state,
  label,
  updateLabel = label,
  disabled,
  retryDisabled = false,
  onUpdate,
  onCancel,
  onDelete,
  onRetry,
}: {
  state: MuscriptorModelStatus | SoundStatus;
  label: string;
  updateLabel?: string;
  disabled: boolean;
  retryDisabled?: boolean;
  onUpdate: () => void;
  onCancel: () => void;
  onDelete: () => void;
  onRetry: () => void;
}) {
  const { t } = useI18n();
  const { installed, downloading, progress, updateAvailable, error } = state;
  const waiting = 'waiting' in state && state.waiting;
  const damaged = 'damaged' in state && state.damaged;
  const hasFiles =
    installed || damaged || ('installedVersion' in state && !!state.installedVersion);
  return (
    <>
      {updateAvailable && !downloading && (
        <button
          className="secondary-button"
          type="button"
          aria-label={t('modelUpdateAction', { model: updateLabel })}
          disabled={disabled}
          onClick={onUpdate}
        >
          {t('omrLocalUpdate')}
        </button>
      )}
      {waiting && (
        <span className="setting-note" role="status">
          {t('audioWaiting')}
        </span>
      )}
      {downloading && !waiting && (
        <span
          className="setting-note"
          role="progressbar"
          aria-label={t('audioDownloading', { percent: progress })}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={progress}
        >
          {t('audioDownloading', { percent: progress })}
        </span>
      )}
      {hasFiles && downloading && (
        <button
          className="secondary-button"
          type="button"
          aria-label={t('modelCancelUpdateAction', { model: updateLabel })}
          disabled={disabled}
          onClick={onCancel}
        >
          {t('cancel')}
        </button>
      )}
      {!installed && !downloading && (error || damaged) && (
        <button
          className="secondary-button"
          type="button"
          disabled={disabled || retryDisabled}
          onClick={onRetry}
        >
          {t('audioRetry')}
        </button>
      )}
      {hasFiles && (
        <DeleteDownloadButton
          label={label}
          disabled={disabled || downloading}
          onDelete={onDelete}
        />
      )}
    </>
  );
}
