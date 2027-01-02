import { invoke } from '@tauri-apps/api/core';
import { useEffect, useRef, useState } from 'react';

import { scanLink, type Entry } from '../bridge.ts';
import { messageKey, useI18n } from '../i18n.ts';
import { useForeground } from '../useForeground.ts';
import { currentScores, sourceId } from './editions.ts';
import type { useLibrary } from './useLibrary.ts';
import type { useOfflineQueue } from './useOfflineQueue.ts';

interface LibraryInfo {
  libraryId: string;
  name: string;
  address: string;
  authorized: boolean;
}
interface RemoteScore {
  documentId: string;
  title: string;
  url: string;
  updatedAt: string;
}
interface RemotePage {
  items: RemoteScore[];
  total: number;
  nextOffset: number | null;
}
interface Catalog {
  info: LibraryInfo;
  items: RemoteScore[];
}
interface Target {
  info: LibraryInfo;
  url: string;
}
interface Removal {
  ids: string[];
  token: string;
  atRisk: number;
}

export type ConnectionAction =
  | { action: 'scan' }
  | { action: 'dismiss' | 'confirmRemove' | 'refresh' }
  | { action: 'scanLibrary'; name: string }
  | { action: 'connect'; url: string; name: string }
  | { action: 'scoreLink' | 'rediscover'; url: string }
  | { action: 'confirm'; name: string }
  | { action: 'browse' | 'switch'; id: string }
  | { action: 'import'; ids: string[] }
  | { action: 'removeMany'; targets: { id: string; savedAt: number }[] };

const preference = 'ossia.mobile.library';
const nameKey = (id: string) => preference + '.name.' + id;

function saveName(info: LibraryInfo) {
  const name = info.name.trim();
  if (name) localStorage.setItem(nameKey(info.libraryId), name);
}

const probe = (url: string) => invoke<LibraryInfo>('probe_library', { url });
const wait = () => new Promise<void>((resolve) => setTimeout(resolve, 1200));

/** Resolve the library first. A scan or discovery never opens a reader or grants access. */
export function useConnections(
  library: ReturnType<typeof useLibrary>,
  queue: ReturnType<typeof useOfflineQueue>,
) {
  const { language, t } = useI18n();
  const [known, setKnown] = useState<LibraryInfo[]>([]);
  const [selected, setSelected] = useState(() => localStorage.getItem(preference));
  const [target, setTarget] = useState<Target>();
  const [catalog, setCatalog] = useState<Catalog>();
  const [deletion, setDeletion] = useState<Removal>();
  const [pairingCode, setCode] = useState<string>();
  const [activity, setActivity] = useState('');
  const [error, setError] = useState<string>();
  const [retry, setRetry] = useState<{ urls: string[]; id: string }>();
  const [size, setSize] = useState<number>();
  const [online, setOnline] = useState<Record<string, boolean>>({});
  const active = useRef(0);
  const pairId = useRef<string | undefined>(undefined);
  const entries = library.entries ?? [];
  const scores = currentScores(entries);
  // Legacy offline entries may have only a library ID. Keep labels stable
  // when scores move in the list, without exposing an internal identifier.
  const unnamed = [...new Set(scores.map(sourceId))]
    .filter((id) => id !== 'local' && id !== 'website' && !localStorage.getItem(nameKey(id)))
    .sort();
  const sources = new Map(
    known.map((info) => [
      info.libraryId,
      {
        id: info.libraryId,
        name: info.name,
        url: info.address,
        authorized: info.authorized,
        online: online[info.libraryId],
      },
    ]),
  );
  for (const item of scores) {
    const id = sourceId(item);
    if (sources.has(id)) continue;
    const url = item.libraryId ? new URL(item.url).origin : '';
    const name =
      id === 'website'
        ? t('public')
        : id === 'local'
          ? t('localSource')
          : (localStorage.getItem(nameKey(id)) ??
            t('unnamedLibrary', { number: unnamed.indexOf(id) + 1 }));
    sources.set(id, { id, name, url, authorized: false, online: undefined });
  }
  const current = selected && sources.has(selected) ? selected : sources.keys().next().value;
  const saved = new Set(
    scores
      .filter((s) => s.libraryId === catalog?.info.libraryId)
      .map((s) => new URL(s.url).searchParams.get('documentId')),
  );
  const sourceName = target?.info.name ?? '';
  function remember(info: LibraryInfo) {
    saveName(info);
    setKnown((list) =>
      list.some((item) => item.libraryId === info.libraryId)
        ? list.map((item) => (item.libraryId === info.libraryId ? info : item))
        : [...list, info],
    );
  }
  function select(id: string) {
    localStorage.setItem(preference, id);
    setSelected(id);
    library.setQuery('');
  }
  async function loadSources() {
    try {
      const sources = await invoke<LibraryInfo[]>('list_libraries');
      sources.forEach(saveName);
      setKnown(sources);
    } catch (reason) {
      setError(t(messageKey(reason)));
    }
  }
  useEffect(() => {
    void loadSources();
    return () => {
      ++active.current;
    };
  }, []);
  useForeground(() => {
    setOnline({});
    void loadSources();
  });
  useEffect(() => {
    if (Object.values(queue.errors).includes('unauthorized')) void loadSources();
  }, [queue.errors]);
  useEffect(() => {
    if (!library.entries) return;
    let live = true;
    const timer = setTimeout(
      () =>
        void invoke<number>('storage_bytes').then(
          (bytes) => {
            if (live) setSize(bytes);
          },
          () => {
            if (live) setSize(undefined);
          },
        ),
      300,
    );
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [library.entries]);

  function reset() {
    ++active.current;
    if (pairId.current)
      void invoke('cancel_pairing', { id: pairId.current }).catch(() => {
        /* expired */
      });
    pairId.current = undefined;
    setTarget(undefined);
    setCode(undefined);
    setDeletion(undefined);
    setCatalog(undefined);
    setActivity('');
    setError(undefined);
    setRetry(undefined);
  }

  async function browse(info: LibraryInfo, task: number) {
    const items = new Map<string, RemoteScore>();
    let offset = 0;
    let total;
    while (task === active.current) {
      const page: RemotePage = await invoke('list_remote', { libraryId: info.libraryId, offset });
      if (total !== undefined && total !== page.total) throw 'versionChanged';
      total = page.total;
      for (const row of page.items) items.set(row.documentId, row);
      if (page.nextOffset === null) {
        if (items.size !== total) throw 'versionChanged';
        break;
      }
      if (page.nextOffset <= offset || page.nextOffset >= total) throw 'corrupt';
      offset = page.nextOffset;
    }
    if (task === active.current) setCatalog({ info, items: [...items.values()] });
  }

  async function importScores(id: string, urls: string[], task: number) {
    select(id);
    const failed: string[] = [];
    const loaded: Entry[] = [];
    let index = 0;
    let reason: unknown;
    for (const url of urls) {
      if (task !== active.current) break;
      setActivity(t('importing', { done: ++index, total: urls.length }));
      try {
        const result = await invoke<Entry>('import_score', {
          url,
          libraryId: id === 'website' ? null : id,
        });
        loaded.push(result);
        await library.refresh();
      } catch (e) {
        failed.push(url);
        reason = e;
      }
    }
    for (const entry of loaded) queue.background(entry);
    if (failed.length && task === active.current) {
      setRetry({ id, urls: failed });
      setError(t('batchFailed', { count: failed.length }) + ' ' + t(messageKey(reason)));
      if (reason === 'unauthorized') await loadSources();
    }
  }

  async function authorize(input: { info: LibraryInfo; url?: string }, name: string, task: number) {
    setTarget(undefined);
    let info = input.info;
    if (!info.authorized) {
      const request = await invoke<{ id: string; code: string }>('request_pairing', {
        url: info.address,
        libraryId: info.libraryId,
        name,
      });
      if (task !== active.current) {
        await invoke('cancel_pairing', { id: request.id });
        return;
      }
      pairId.current = request.id;
      setCode(request.code);
      while (task === active.current) {
        await wait();
        if (task !== active.current) return;
        const approved = await invoke<LibraryInfo | null>('poll_pairing', { id: request.id });
        if (!approved) continue;
        info = approved;
        break;
      }
    }
    if (task !== active.current) return;
    pairId.current = undefined;
    setCode(undefined);
    if (info.libraryId !== 'website') {
      remember(info);
      setOnline((all) => ({ ...all, [info.libraryId]: true }));
    }
    if (input.url) await importScores(info.libraryId, [input.url], task);
    else {
      select(info.libraryId);
      await browse(info, task);
    }
  }

  async function connect(
    raw: string,
    task: number,
    intent: { kind: 'score' } | { kind: 'library'; name: string },
  ) {
    const url = raw.trim();
    const invalid = intent.kind === 'library' ? 'invalidLibraryLink' : 'invalidScoreLink';
    let parsed: URL;
    try {
      parsed = new URL(url);
    } catch {
      throw invalid;
    }
    if (
      parsed.username ||
      parsed.password ||
      parsed.hash ||
      !['https:', 'http:'].includes(parsed.protocol)
    )
      throw invalid;
    const website = parsed.origin === 'https://ossia.apporz.com';
    if (intent.kind === 'library') {
      if (website || parsed.pathname !== '/' || parsed.search) throw invalid;
    } else if (website) {
      const slug = /^\/(?:zh\/)?scores\/([a-z0-9]+(?:-[a-z0-9]+)*)\/?$/.exec(parsed.pathname)?.[1];
      if (!slug || slug.length > 128 || parsed.search || parsed.href !== url) throw invalid;
      setTarget({
        info: { libraryId: 'website', address: parsed.origin, name: t('public'), authorized: true },
        url,
      });
      return;
    } else if (
      parsed.pathname !== '/scores' ||
      !/^\?documentId=[a-fA-F0-9]{8}(?:-[a-fA-F0-9]{4}){3}-[a-fA-F0-9]{12}$/.test(parsed.search)
    ) {
      throw invalid;
    }
    const info = await probe(url).catch((reason: unknown) => {
      throw reason === 'unsupported' || reason === 'invalid' ? invalid : reason;
    });
    if (task !== active.current) return;
    if (intent.kind === 'library') await authorize({ info }, intent.name, task);
    else setTarget({ info, url });
  }

  async function run(event: ConnectionAction | { action: 'retry' }) {
    if (event.action === 'dismiss') return reset();
    if (event.action === 'rediscover') {
      try {
        const info = await probe(event.url);
        if (!info.authorized) {
          if (known.some((item) => item.libraryId === info.libraryId)) await loadSources();
          return;
        }
        remember(info);
        setOnline((all) => ({ ...all, [info.libraryId]: true }));
        if (!online[info.libraryId]) queue.syncAll(info.libraryId);
      } catch {
        const source = known.find((item) => item.address === event.url);
        if (source) setOnline((all) => ({ ...all, [source.libraryId]: false }));
      }
      return;
    }
    if (activity) return;
    const task = ++active.current;
    setError(undefined);
    setRetry(undefined);
    setActivity(t('loading'));
    try {
      switch (event.action) {
        case 'switch':
          if (sources.has(event.id)) select(event.id);
          break;
        case 'refresh':
          queue.syncAll(current);
          await loadSources();
          await library.refresh();
          break;
        case 'scan':
        case 'scanLibrary': {
          const url = await scanLink(
            t(event.action === 'scan' ? 'scanHint' : 'scanLibraryHint'),
            t('cancel'),
          );
          if (url && task === active.current)
            await connect(
              url,
              task,
              event.action === 'scan' ? { kind: 'score' } : { kind: 'library', name: event.name },
            );
          break;
        }
        case 'scoreLink':
          await connect(event.url, task, { kind: 'score' });
          break;
        case 'connect':
          await connect(event.url, task, { kind: 'library', name: event.name });
          break;
        case 'confirm':
          if (target) await authorize(target, event.name, task);
          break;
        case 'browse': {
          const info = known.find((item) => item.libraryId === event.id);
          if (!info) throw 'unauthorized';
          await browse(info, task);
          break;
        }
        case 'import':
          if (catalog) {
            const ids = new Set(event.ids);
            setCatalog(undefined);
            await importScores(
              catalog.info.libraryId,
              catalog.items
                .filter((item) => ids.has(item.documentId) && !saved.has(item.documentId))
                .map((item) => item.url),
              task,
            );
          }
          break;
        case 'retry':
          if (retry) await importScores(retry.id, retry.urls, task);
          break;
        case 'removeMany': {
          const ids = event.targets.map((item) => {
            if (
              !scores.some(
                (score) =>
                  sourceId(score) === current &&
                  score.id === item.id &&
                  score.savedAt === item.savedAt,
              )
            )
              throw 'versionChanged';
            return item.id;
          });
          if (!ids.length) break;
          const plan = await invoke<{ token: string; atRisk: number }>('removal_plan', { ids });
          if (task === active.current) setDeletion({ ids, ...plan });
          break;
        }
        case 'confirmRemove':
          if (deletion) {
            setDeletion(undefined);
            await invoke('remove_scores', { ids: deletion.ids, token: deletion.token });
            await library.refresh();
          }
          break;
      }
    } catch (reason) {
      if (task === active.current) {
        setError(t(reason === 'versionChanged' ? 'stale' : messageKey(reason)));
        if (reason === 'unauthorized') await loadSources();
      }
    } finally {
      if (task === active.current) {
        setActivity('');
        setCode(undefined);
        pairId.current = undefined;
      }
    }
  }

  const unit =
    size && size >= 1e9
      ? 'gigabyte'
      : size && size >= 1e6
        ? 'megabyte'
        : size && size >= 1e3
          ? 'kilobyte'
          : 'byte';
  const divisor = { gigabyte: 1e9, megabyte: 1e6, kilobyte: 1e3, byte: 1 }[unit];
  return {
    run,
    reset,
    retry,
    activity,
    error,
    state: {
      storageSize:
        size === undefined
          ? undefined
          : new Intl.NumberFormat(language, {
              style: 'unit',
              unit,
              maximumFractionDigits: 1,
            }).format(size / divisor),
      sources: [...sources.values()],
      sourceId: current,
      pairingCode,
      deletion: deletion && { count: deletion.ids.length, atRisk: deletion.atRisk },
      confirmation: target && t('confirmScore', { name: sourceName }),
      confirmLabel: target && t('importScore'),
      catalog: catalog && {
        name: catalog.info.name,
        items: catalog.items.map((item) => ({
          id: item.documentId,
          title: item.title,
          saved: saved.has(item.documentId),
        })),
      },
    },
  };
}
