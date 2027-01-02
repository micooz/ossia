import { ScoreVersionSelector } from '@ossia/viewer/components/ScoreVersionSelector.tsx';
import {
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
} from '@ossia/viewer/components/ui/dropdown-menu.tsx';
import { useState } from 'react';

import type { Entry } from '../bridge.ts';
import { useI18n, messageKey } from '../i18n.ts';
import { scoreId } from '../library/editions.ts';
import { OfflineIcon } from '../library/OfflineStatus.tsx';

/** Avoid reserving header space for a menu when no other edition exists. */
export function editionOptions(current: Entry, entries: Entry[] | null) {
  const versions =
    entries
      ?.filter((item) => scoreId(item) === scoreId(current))
      .sort(
        (a, b) =>
          Number(!!a.archived) - Number(!!b.archived) ||
          (b.sequence ?? 0) - (a.sequence ?? 0) ||
          b.savedAt - a.savedAt,
      ) ?? [];
  const active = versions.find(
    (item) =>
      item.savedAt === current.savedAt &&
      (item.id === current.id || (!!item.markKey && item.markKey === current.markKey)),
  );
  if (
    versions.length < 2 &&
    !current.draft &&
    !current.archived &&
    current.sequence == null &&
    active
  )
    return null;
  if (!versions.length) return null;
  return { versions, active };
}

/** Select only editions of this score, keeping the current render pinned on failure. */
export function EditionSwitcher({
  current,
  versions,
  active,
  busy,
  onSelect,
}: {
  current: Entry;
  versions: Entry[];
  active?: Entry;
  busy: boolean;
  onSelect: (entry: Entry) => Promise<void>;
}) {
  const { language, t } = useI18n();
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string>();
  const label = (v: Entry) =>
    v.draft
      ? t('draft')
      : v.sequence != null
        ? t('edition', { number: v.sequence })
        : v.archived
          ? t('archived')
          : t('latest');
  async function select(item: Entry) {
    if (busy) return;
    setError(undefined);
    try {
      if (item !== active) await onSelect(item);
      setOpen(false);
    } catch (reason) {
      setError(t(messageKey(reason)));
    }
  }
  return (
    <ScoreVersionSelector
      versionLabel={label(active ?? current)}
      open={open}
      onOpenChange={(value) => {
        if (!busy) {
          setOpen(value);
          setError(undefined);
        }
      }}
    >
      <DropdownMenuRadioGroup value={active?.id ?? ''}>
        {versions.map((item) => {
          return (
            <DropdownMenuRadioItem
              key={item.id}
              value={item.id}
              disabled={busy}
              onSelect={(event) => {
                event.preventDefault();
                void select(item);
              }}
            >
              <span className="mobile-version-name">
                {label(item)} <OfflineIcon entry={item} />
              </span>
              <span className="ui-menu-item-description">
                {new Date(item.versionCreatedAt ?? item.savedAt).toLocaleString(language)}
              </span>
              {item.versionSummary && (
                <span className="ui-menu-item-description">{item.versionSummary}</span>
              )}
              {item.retained && <span className="ui-menu-item-description">{t('retained')}</span>}
            </DropdownMenuRadioItem>
          );
        })}
      </DropdownMenuRadioGroup>
      {error && <p role="alert">{error}</p>}
    </ScoreVersionSelector>
  );
}
