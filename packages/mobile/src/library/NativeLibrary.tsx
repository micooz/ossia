import { friendlyScoreTime } from '@ossia/viewer/utils/friendlyScoreTime.ts';
import { Channel, invoke } from '@tauri-apps/api/core';
import { useLayoutEffect, useRef, useState } from 'react';

import { backEdge, type Entry } from '../bridge.ts';
import { useI18n } from '../i18n.ts';
import { groupEditions, sourceId } from './editions.ts';
import type { useImportDialog } from './ImportDialog.tsx';
import { nativeLabels } from './nativeLabels.ts';
import { loadThumbnail } from './thumbnail.ts';
import { useConnections, type ConnectionAction } from './useConnections.ts';
import type { useLibrary } from './useLibrary.ts';
import type { useOfflineQueue } from './useOfflineQueue.ts';

type Action =
  | ConnectionAction
  | { action: 'back' }
  | { action: 'retry' }
  | { action: 'cancel' }
  | { action: 'reload' }
  | { action: 'open'; id: string; savedAt: number }
  | { action: 'thumbnail'; id: string; savedAt: number };

/** Keep React in charge of jobs and the pinned edition while SwiftUI owns the library. */
export function NativeLibrary({
  library,
  busy,
  downloading,
  reading,
  returning,
  onReturn,
  progress,
  form,
  queue,
  open,
}: {
  library: ReturnType<typeof useLibrary>;
  busy: boolean;
  downloading: boolean;
  reading: boolean;
  returning: boolean;
  onReturn: () => void;
  progress: Record<string, [number, number]>;
  form: ReturnType<typeof useImportDialog>;
  queue: ReturnType<typeof useOfflineQueue>;
  open: (target: Entry | string, reconnect?: boolean) => Promise<void>;
}) {
  const { language, t } = useI18n();
  const connection = useConnections(library, queue);
  const [failure, setFailure] = useState<Error>();
  const { entries, listFailed } = library;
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
    if (busy) return;
    switch (event.action) {
      case 'back':
        return;
      case 'reload':
        return library.retry();
      case 'cancel':
        connection.reset();
        return form.reset();
      case 'retry':
        if (connection.retry) return void connection.run(event);
        if (form.target) void open(form.target, form.repair);
        return;
      case 'open': {
        const entry = entries?.find(
          (item) => item.id === event.id && item.savedAt === event.savedAt,
        );
        if (!entry || listFailed) return form.failed('versionChanged');
        void open(entry);
        return;
      }
      default:
        return void connection.run(event);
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
      'playable',
      'readable',
      'damaged',
      'pending',
      'preparing',
    ] as const;
    const now = new Date();
    function time(value: number) {
      const result = friendlyScoreTime(new Date(value).toISOString(), now, language);
      switch (result.kind) {
        case 'today':
          return result.time;
        case 'yesterday':
          return t('yesterday');
        case 'day-before-yesterday':
          return t('beforeYesterday');
        case 'this-week':
          return t('thisWeek');
        case 'date':
          return result.date;
      }
    }
    // Keep the native list on its last complete snapshot through the local open/close.
    const navigating = !reading && busy && !downloading && !connection.activity;
    const state = {
      navigating,
      ...connection.state,
      language,
      reading,
      backEdge,
      returning,
      canGoBack: reading && canGoBack,
      busy: busy || !!connection.activity,
      listFailed,
      // Local navigation locks the list without presenting a progress overlay.
      activity: connection.activity || (downloading ? t('opening') : ''),
      error: connection.error ?? form.error,
      canRetry: !!form.target || !!connection.retry,
      retryTitle: typeof form.target === 'object' ? title(form.target) : null,
      repair: form.repair,
      labels: {
        ...Object.fromEntries(labels.map((key) => [key, t(key)])),
        ...nativeLabels(language),
        failed: language === 'zh-CN' ? '操作失败' : 'Operation failed',
      },
      rows:
        reading || navigating || !entries
          ? null
          : Array.from(groupEditions(entries).values(), (group) => {
              const entry = group[0]!;
              const counts = queue.progress[entry.id] ?? progress[entry.id];
              const issue = queue.errors[entry.id];
              const status = group.some((item) => item.offline?.state === 'damaged')
                ? 'damaged'
                : counts || group.some((item) => item.offline?.state === 'preparing')
                  ? 'preparing'
                  : group.every((item) => item.offline?.state === 'playable')
                    ? 'playable'
                    : 'readable';
              const importedAt = entry.importedAt ?? entry.savedAt;
              const modifiedAt = Math.max(...group.map((i) => i.modifiedAt ?? i.savedAt));
              return {
                id: entry.id,
                sourceId: sourceId(entry),
                title: title(entry),
                savedAt: entry.savedAt,
                importedAt,
                modifiedAt,
                imported: time(importedAt),
                modified: time(modifiedAt),
                search: [entry.title.zh, entry.title.en].join('\n'),
                detail: entry.pages === 1 ? t('page') : t('pages', { count: entry.pages }),
                status,
                offline: t(status === 'preparing' && !counts ? 'pending' : status),
                progress: counts,
                issue:
                  issue && issue !== 'unavailable'
                    ? t(issue)
                    : !counts && group.some((item) => item.offline?.issues.length)
                      ? t('playbackIssue')
                      : null,
                markStatus: group.some((i) => i.markStatus === 'failed')
                  ? 'failed'
                  : group.some((i) => i.markStatus === 'conflict')
                    ? 'conflict'
                    : group.some((i) => i.marksPending)
                      ? 'pending'
                      : group.some((i) => i.retained)
                        ? 'retained'
                        : null,
                notes: [
                  group.some((item) => item.retained) && t('retained'),
                  group.some((item) => item.marksPending) && t('marksPending'),
                  group.some((item) => item.markStatus === 'conflict') && t('reviewMarks'),
                  group.some((item) => item.markStatus === 'failed') && t('marksFailed'),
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
