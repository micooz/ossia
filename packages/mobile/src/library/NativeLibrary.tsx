import { Channel, invoke } from '@tauri-apps/api/core';
import { useLayoutEffect, useRef, useState } from 'react';

import { backEdge, type Entry } from '../bridge.ts';
import { messageKey, useI18n } from '../i18n.ts';
import type { useImportDialog } from './ImportDialog.tsx';
import { reclaimStorage } from './StorageDialog.tsx';
import { loadThumbnail } from './thumbnail.ts';
import type { useLibrary } from './useLibrary.ts';

type Action =
  | { action: 'back' | 'scan' | 'verify' | 'reload' | 'retry' | 'cancel' | 'clean' }
  | { action: 'open' | 'remove' | 'thumbnail'; id: string; savedAt: number };

/** Keep React in charge of jobs and the pinned edition while SwiftUI owns the library. */
export function NativeLibrary({
  library,
  busy,
  reading,
  returning,
  onReturn,
  progress,
  form,
  scan,
  open,
}: {
  library: ReturnType<typeof useLibrary>;
  busy: boolean;
  reading: boolean;
  returning: boolean;
  onReturn: () => void;
  progress: Record<string, [number, number]>;
  form: ReturnType<typeof useImportDialog>;
  scan: () => Promise<void>;
  open: (target: Entry | string, reconnect?: boolean) => Promise<void>;
}) {
  const { language, t } = useI18n();
  const [cleaning, setCleaning] = useState(false);
  const [result, setResult] = useState('');
  const [failure, setFailure] = useState<Error>();
  const { entries, listFailed, checking, checkResult } = library;
  const locked = busy || cleaning || Object.keys(progress).length > 0;
  const channel = useRef<Channel<Action> | null>(null);
  const previous = useRef('');
  const title = (entry: Entry) => (language === 'zh-CN' ? entry.title.zh : entry.title.en);

  const [canGoBack, setCanGoBack] = useState(false);
  useLayoutEffect(() => {
    if (!reading) return;
    // The reader owns the save guard. Its button is absent in fullscreen.
    const sync = () =>
      setCanGoBack(
        !!document.querySelector('.mobile-reader .reader-back:enabled') &&
          !document.querySelector('dialog[open], [role="dialog"], [role="menu"]'),
      );
    sync();
    const observer = new MutationObserver(sync);
    observer.observe(document.body, {
      subtree: true,
      childList: true,
      attributeFilter: ['disabled', 'open', 'role'],
    });
    return () => observer.disconnect();
  }, [reading]);

  async function clean(entry: Entry | null) {
    setCleaning(true);
    try {
      const size = await reclaimStorage(entry, language);
      setResult(t('freed', { size }));
    } catch (reason) {
      setResult(t(reason === 'versionChanged' ? 'stale' : messageKey(reason)));
    } finally {
      await library.refresh();
      setCleaning(false);
    }
  }

  function handle(event: Action) {
    if (event.action === 'thumbnail') {
      const { id, savedAt } = event;
      void loadThumbnail({ id, savedAt }).then((png) =>
        invoke('plugin:ossia-native|thumbnail', { id, savedAt, png }),
      );
      return;
    }
    if (reading) {
      if (event.action === 'back' && canGoBack) onReturn();
      return;
    }
    if (busy || cleaning) return;
    setResult('');
    switch (event.action) {
      case 'reload':
        return library.retry();
      case 'cancel':
        return form.reset();
      case 'scan':
        return void scan();
      case 'retry':
        if (form.target) void open(form.target, form.repair);
        return;
      case 'verify':
        if (!locked) void library.verify();
        return;
      case 'clean':
        if (!locked) void clean(null);
        return;
      case 'open':
      case 'remove': {
        const entry = entries?.find(
          (item) => item.id === event.id && item.savedAt === event.savedAt,
        );
        if (!entry || listFailed) return setResult(t('stale'));
        if (event.action === 'open') void open(entry);
        else if (!locked && !entry.protected) void clean(entry);
      }
    }
  }

  useLayoutEffect(() => {
    const first = !channel.current;
    channel.current ??= new Channel<Action>();
    channel.current.onmessage = handle;
    const labels = [
      'scores',
      'showGrid',
      'showList',
      'settings',
      'scan',
      'version',
      'license',
      'localScores',
      'playable',
      'manage',
      'verify',
      'searchHint',
      'noMatches',
      'loading',
      'empty',
      'emptyHint',
      'listFailed',
      'retry',
      'cancel',
      'failed',
      'repair',
      'storageHint',
      'clean',
      'cleanHint',
      'remove',
      'protected',
    ] as const;
    const time = new Intl.DateTimeFormat(language, { dateStyle: 'short', timeStyle: 'short' });
    const state = {
      reading,
      backEdge,
      returning,
      canGoBack: reading && canGoBack,
      busy: busy || cleaning,
      locked,
      listFailed,
      checking,
      activity: t(checking ? 'verifying' : cleaning ? 'cleaning' : 'opening'),
      notice: result || checkResult,
      error: form.error,
      canRetry: !!form.target,
      retryTitle: typeof form.target === 'object' ? title(form.target) : null,
      repair: form.repair,
      labels: Object.fromEntries(labels.map((key) => [key, t(key)])),
      rows: reading
        ? null
        : entries?.map((entry) => {
            const state = entry.offline?.state ?? 'readable';
            const counts = progress[entry.id];
            const source = entry.kind === 'public' ? t('public') : new URL(entry.url).host;
            const saved = time.format(entry.savedAt);
            const pages = entry.pages === 1 ? t('page') : t('pages', { count: entry.pages });
            return {
              id: entry.id,
              savedAt: entry.savedAt,
              title: title(entry),
              search: [entry.title.zh, entry.title.en, entry.url, source].join('\n'),
              detail: source + ' · ' + pages,
              saved: entry.kind === 'private' ? t('saved', { time: saved }) : null,
              status: state,
              offline: state === 'preparing' && !counts ? t('pending') : t(state),
              progress: counts,
              protected: !!entry.protected,
              confirmation:
                t('removeHint', { title: title(entry) }) + '\n' + source + ' · ' + saved,
              notes: [
                entry.archived &&
                  t('archived') +
                    ' · ' +
                    (entry.copiedMarks ? t('copied', { count: entry.copiedMarks }) : t('retained')),
                entry.marksPending && t('marksPending'),
                entry.markStatus === 'conflict' && t('reviewMarks'),
                entry.markStatus === 'failed' && t('marksFailed'),
              ].filter(Boolean),
            };
          }),
    };
    const json = JSON.stringify(state);
    if (previous.current === json) return;
    previous.current = json;
    // Register once. Replacing the channel would terminate its ordered stream.
    void invoke('plugin:ossia-native|library', {
      state,
      actions: first ? channel.current : undefined,
    }).catch((reason) => setFailure(new Error(String(reason))));
  });
  if (failure)
    return (
      <p role="alert">
        {t('listFailed')} {failure.message}
      </p>
    );
  return null;
}
