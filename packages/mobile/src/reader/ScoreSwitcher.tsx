import { ScoreTitleSelector } from '@ossia/viewer/components/ScoreTitleSelector.tsx';
import { useState } from 'react';

import { nativeLibrary, type Entry } from '../bridge.ts';
import { messageKey, useI18n } from '../i18n.ts';
import { currentScores, sourceId, scoreId } from '../library/editions.ts';
import { OfflineIcon } from '../library/OfflineStatus.tsx';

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
  const items = currentScores(entries ?? []).filter(
    (item) => (!nativeLibrary && !current.libraryId) || sourceId(item) === sourceId(current),
  );
  const selected = items.find((item) => scoreId(item) === scoreId(current));
  if (!items.length || (items.length === 1 && selected))
    return (
      <>
        <span className="topbar-title" dir="auto">
          {title(current)}
        </span>
        <OfflineIcon entry={current} />
      </>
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
      titleSuffix={<OfflineIcon entry={current} />}
      selectedId={selected?.id}
      busy={busy}
      copyable={false}
      open={open}
      onOpenChange={(next) => {
        if (busy) return;
        setOpen(next);
        setError(undefined);
      }}
      items={items.map((entry) => ({
        id: entry.id,
        entry,
        title: title(entry),
        description: (
          <>
            <span className="ui-menu-item-description">
              {entry.kind === 'public'
                ? t('public')
                : nativeLibrary || entry.libraryId
                  ? t('pages', { count: entry.pages })
                  : new URL(entry.url).host}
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
