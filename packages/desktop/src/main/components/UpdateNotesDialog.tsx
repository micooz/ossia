import { useEffect, useRef, useState } from 'react';

import type { UpdateNotes } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { closeDialog, openDialog } from '../utils/dialog.ts';
import { renderReleaseNotes, secureLinks } from '../utils/releaseNotes.ts';

export function UpdateNotesDialog({
  notes,
  isDebugBuild,
  versionChanged,
  onUpdate,
  onClose,
  onOpenLink,
}: {
  notes: UpdateNotes;
  isDebugBuild: boolean;
  versionChanged: boolean;
  onUpdate?: () => void;
  onClose: () => void;
  onOpenLink: (url: string) => void;
}) {
  const { language, t } = useI18n();
  const [showDebugNotice, setShowDebugNotice] = useState(false);
  const closing = useRef(false);
  const dialog = useRef<HTMLDialogElement>(null);
  const content = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!dialog.current) return;
    openDialog(dialog.current);
    dialog.current.querySelector('h2')?.focus();
  }, []);

  useEffect(() => {
    const root = content.current;
    if (!root) return;
    if (!notes.maintenanceOnly) {
      renderReleaseNotes(root, notes, language, t('updateOtherChanges'));
    }
    if (notes.maintenanceOnly || !root.textContent?.trim()) {
      const notice = document.createElement('p');
      notice.className = 'release-notes-maintenance';
      notice.textContent = t(notes.maintenanceOnly ? 'updateMaintenanceOnly' : 'noUpdateNotes');
      root.replaceChildren(notice);
    }
  }, [notes, language, t]);

  useEffect(() => {
    const root = content.current;
    if (!root) return;
    secureLinks(root);
    const click = (event: MouseEvent) => {
      const link = (event.target as Element | null)?.closest<HTMLAnchorElement>('a[href]');
      if (!link) return;
      event.preventDefault();
      onOpenLink(link.href);
    };
    root.addEventListener('click', click);
    return () => root.removeEventListener('click', click);
  }, [notes, onOpenLink]);

  async function close(confirm = false) {
    if (closing.current) return;
    closing.current = true;
    if (dialog.current) await closeDialog(dialog.current);
    onClose();
    if (confirm) onUpdate?.();
  }
  const version = (value: string) => value.replace(/^v/, '');

  return (
    <dialog
      ref={dialog}
      className="service-dialog update-notes-dialog"
      aria-labelledby="update-notes-title"
      onCancel={(event) => {
        event.preventDefault();
        void close();
      }}
    >
      <div className="update-notes-header">
        <h2 id="update-notes-title" tabIndex={-1} autoFocus>
          {t('updateNotesTitle', { version: version(notes.to) })}
        </h2>
        {version(notes.from) !== version(notes.to) && (
          <p className="update-notes-range">
            v{version(notes.from)} → v{version(notes.to)}
          </p>
        )}
        {versionChanged && (
          <p className="update-notes-range" role="status">
            {t('updateVersionChanged')}
          </p>
        )}
      </div>
      <div className="update-notes-content release-notes-content" ref={content} />
      <footer className="update-notes-footer action-row">
        {isDebugBuild && (
          <span className="update-notes-notice" role="status">
            {showDebugNotice && t('updateDebugNotice')}
          </span>
        )}
        <button className="text-action" type="button" onClick={() => void close()}>
          {t('close')}
        </button>
        {(isDebugBuild || onUpdate) && (
          <button
            className="primary"
            type="button"
            onClick={() => {
              if (isDebugBuild) setShowDebugNotice(true);
              else void close(true);
            }}
          >
            {t('updateAction')}
          </button>
        )}
      </footer>
    </dialog>
  );
}
