import { useState, useEffect } from 'react';

import { listScores, verifyScores, type Entry, type Opened } from '../bridge.ts';
import { useI18n } from '../i18n.ts';

/** Own the visible index, its search query and integrity check results. */
export function useLibrary() {
  const { t } = useI18n();
  const [entries, setEntries] = useState<Entry[] | null>(null);
  const [listFailed, setListFailed] = useState(false);
  const [query, setQuery] = useState('');
  const [checking, setChecking] = useState(false);
  const [checkResult, setCheckResult] = useState('');
  useEffect(() => {
    if (listFailed) return;
    let current = true;
    listScores().then(
      (items) => current && setEntries(items),
      () => current && setListFailed(true),
    );
    return () => {
      current = false;
    };
  }, [listFailed]);

  async function verify() {
    setChecking(true);
    try {
      const checked = await verifyScores();
      setEntries(checked);
      setCheckResult(
        t(checked.length === 1 ? 'verifiedOne' : 'verified', {
          count: checked.length,
          ready: checked.filter((item) => item.offline?.state === 'playable').length,
        }),
      );
    } catch {
      setCheckResult(t('checkFailed'));
    } finally {
      setChecking(false);
    }
  }

  function refresh() {
    return listScores().then(setEntries, () => setListFailed(true));
  }

  async function openedScore(opened: Opened, imported: boolean) {
    if (imported && !opened.cached) {
      // Scanning a new address may relocate other scores from this library too.
      await refresh();
      setQuery('');
    } else {
      setEntries(
        (items) =>
          items?.map((item) =>
            item.id === opened.entry.id && item.savedAt <= opened.entry.savedAt
              ? opened.entry
              : item,
          ) ?? null,
      );
    }
  }
  return {
    entries,
    setEntries,
    listFailed,
    retry: () => setListFailed(false),
    query,
    setQuery,
    checking,
    checkResult,
    clearCheck: () => setCheckResult(''),
    verify,
    openedScore,
    refresh,
  };
}
