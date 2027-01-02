import { ScoreTitleSelector } from '@ossia/viewer/components/ScoreTitleSelector.tsx';
import { useState } from 'react';

import type { Entry } from '../bridge.ts';
import { messageKey, useI18n } from '../i18n.ts';

import './ScoreSwitcher.css';

/** Choose another saved edition without changing the library's search or scroll position. */
export function ScoreSwitcher({
  current,
  entries,
  busy,
  onSelect,
}: {
  current: Entry;
  entries: Entry[] | null;
  busy: boolean;
  onSelect: (entry: Entry) => Promise<void>;
}) {
  const { language, t } = useI18n();
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<{ id: string; message: string }>();
  const title = (entry: Entry) => (language === 'zh-CN' ? entry.title.zh : entry.title.en);
  // An update can move the pinned edition to an archive under a different entry ID.
  const selected = entries?.find(
    (entry) =>
      entry.savedAt === current.savedAt &&
      (entry.id === current.id || (entry.markKey && entry.markKey === current.markKey)),
  );
  if (!entries?.length || (entries.length === 1 && selected))
    return (
      <span className="topbar-title" dir="auto">
        {title(current)}
      </span>
    );

  async function select(entry: Entry) {
    setError(undefined);
    try {
      await onSelect(entry);
      setOpen(false);
    } catch (reason) {
      setError({ id: entry.id, message: t(messageKey(reason)) });
    }
  }

  return (
    <ScoreTitleSelector
      title={title(current)}
      selectedId={selected?.id}
      busy={busy}
      copyable={false}
      open={open}
      onOpenChange={(next) => {
        if (busy) return;
        setOpen(next);
        setError(undefined);
      }}
      items={entries.map((entry) => ({
        id: entry.id,
        entry,
        title: title(entry),
        description: (
          <>
            <span className="ui-menu-item-description">
              {entry.kind === 'public' ? t('public') : new URL(entry.url).host}
              {entry.archived &&
                ' · ' + t('archived') + ' · ' + new Date(entry.savedAt).toLocaleString(language)}
            </span>
            {error?.id === entry.id && <span role="alert">{error.message}</span>}
          </>
        ),
      }))}
      onSelect={({ entry }, event) => {
        // Keep the current reader pinned and the menu open until the new edition is ready.
        event.preventDefault();
        void select(entry);
      }}
    >
      {busy && <p role="status">{t('opening')}</p>}
    </ScoreTitleSelector>
  );
}
