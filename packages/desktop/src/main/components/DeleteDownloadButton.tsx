import { Trash2 } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { useI18n } from '../../i18n.tsx';

export function DeleteDownloadButton({
  label,
  disabled,
  onDelete,
}: {
  label: string;
  disabled: boolean;
  onDelete: () => void;
}) {
  const { t } = useI18n();
  const [confirming, setConfirming] = useState(false);
  const buttonRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!confirming) return;
    const dismiss = (event: PointerEvent) => {
      if (!buttonRef.current?.contains(event.target as Node)) setConfirming(false);
    };
    const dismissOnWindowBlur = () => setConfirming(false);
    document.addEventListener('pointerdown', dismiss, true);
    window.addEventListener('blur', dismissOnWindowBlur);
    return () => {
      document.removeEventListener('pointerdown', dismiss, true);
      window.removeEventListener('blur', dismissOnWindowBlur);
    };
  }, [confirming]);
  const action = t(confirming ? 'confirmDelete' : 'deleteDownload');
  return (
    <button
      ref={buttonRef}
      className={`score-icon-button score-delete-button download-delete${confirming ? ' is-confirming' : ''}`}
      type="button"
      aria-label={`${action} ${label}`}
      disabled={disabled}
      onBlur={() => setConfirming(false)}
      onClick={() => {
        if (confirming) {
          setConfirming(false);
          onDelete();
        } else setConfirming(true);
      }}
    >
      <Trash2 aria-hidden="true" />
      {confirming && <span>{t('confirmShort')}</span>}
    </button>
  );
}
