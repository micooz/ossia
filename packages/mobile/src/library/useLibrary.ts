import { useRef, useState, useEffect } from 'react';

import { listScores, verifyScores, type Entry, type Opened } from '../bridge.ts';
import { useI18n } from '../i18n.ts';

/** Own the visible index, its search query and integrity check results. */
export function useLibrary() {
  const { t } = useI18n();
  const revision = useRef(0);
  const [entries, setEntries] = useState<Entry[] | null>(null);
  const [listFailed, setListFailed] = useState(false);
  const [query, setQuery] = useState('');
  const [checking, setChecking] = useState(false);
  const [checkResult, setCheckResult] = useState('');
  useEffect(() => {
    if (listFailed) return;
    const request = ++revision.current;
    listScores().then(
      (items) => request === revision.current && setEntries(items),
      () => request === revision.current && setListFailed(true),
    );
    return () => {
      ++revision.current;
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
    const request = ++revision.current;
    return listScores().then(
      (items) => {
        if (request === revision.current) setEntries(items);
      },
      () => {
        if (request === revision.current) setListFailed(true);
      },
    );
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
