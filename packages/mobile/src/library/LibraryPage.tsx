import { Button } from '@ossia/viewer/components/ui/button.tsx';
import { Input } from '@ossia/viewer/components/ui/input.tsx';
import {
  BookOpen,
  ListChecks,
  HardDrive,
  LockKeyhole,
  Trash2,
  ChevronRight,
  CircleAlert,
  ScanQrCode,
  Search,
  SearchX,
} from 'lucide-react';
import { useMemo, useState } from 'react';

import icon from '../../../desktop/src/main/assets/ossia-icon.svg';
import wordmark from '../../../desktop/src/main/assets/ossia-logo.svg';
import type { Entry } from '../bridge.ts';
import { useI18n } from '../i18n.ts';
import { OfflineStatus } from './OfflineStatus.tsx';
import { PageThumbnail } from './PageThumbnail.tsx';
import { StorageDialog } from './StorageDialog.tsx';
import type { useLibrary } from './useLibrary.ts';

/** Local search and offline capabilities of the device's saved scores. */
export function LibraryPage({
  library,
  busy,
  opening,
  progress,
  scan,
  open,
}: {
  library: ReturnType<typeof useLibrary>;
  busy: boolean;
  opening: boolean;
  progress: Record<string, [number, number]>;
  scan: () => void;
  open: (entry: Entry) => void;
}) {
  const { entries, listFailed, retry, query, setQuery, checking, checkResult, verify } = library;
  const { language, t } = useI18n();
  const [managing, setManaging] = useState(false);
  const [target, setTarget] = useState<Entry | null | undefined>();
  const [result, setResult] = useState('');
  const locked = busy || Object.keys(progress).length > 0;
  const savedTime = useMemo(
    () =>
      new Intl.DateTimeFormat(language, {
        dateStyle: 'short',
        timeStyle: 'short',
      }),
    [language],
  );
  const actions = (
    <div className="library-actions">
      <Button disabled={busy} className="library-primary" onClick={scan}>
        <ScanQrCode size={18} aria-hidden />
        {t('scan')}
      </Button>
    </div>
  );

  const needle = query.trim().toLowerCase();
  const filtered = entries?.filter(({ title, url, kind }) =>
    [title.zh, title.en, url, kind === 'public' ? t('public') : ''].some((field) =>
      field.toLowerCase().includes(needle),
    ),
  );

  return (
    <div className="library-content">
      <header>
        <h1>
          <img src={icon} width="26" height="26" alt="" />
          <img src={wordmark} width="64" alt="Ossia" />
        </h1>
        {entries && !listFailed && (
          <Button
            variant="ghost"
            disabled={locked}
            onClick={() => {
              setManaging(!managing);
              library.clearCheck();
              setResult('');
            }}
          >
            <HardDrive size={18} aria-hidden />
            {managing ? t('done') : t('manage')}
          </Button>
        )}
      </header>
      {managing && (
        <div className="storage-tools">
          <p className="library-check">{t('storageHint')}</p>
          <Button disabled={locked} onClick={() => setTarget(null)}>
            {t('clean')}
          </Button>
        </div>
      )}
      {result && (
        <p role="status" className="library-check">
          {result}
        </p>
      )}
      {target !== undefined && (
        <StorageDialog
          target={target}
          refresh={library.refresh}
          finish={(message) => {
            setTarget(undefined);
            setResult(message);
          }}
        />
      )}
      {listFailed ? (
        <div className="library-state" role="alert">
          <CircleAlert size={32} aria-hidden />
          <h2>{t('listFailed')}</h2>
          <Button onClick={retry}>{t('retry')}</Button>
        </div>
      ) : !entries ? (
        <div className="library-state" role="status">
          <BookOpen size={32} aria-hidden />
          <h2>{t('loading')}</h2>
        </div>
      ) : !entries.length ? (
        <div className="library-state">
          <BookOpen size={32} aria-hidden />
          <h2>{t('empty')}</h2>
          <p>{t('emptyHint')}</p>
          {!managing && actions}
        </div>
      ) : (
        <>
          {!managing && actions}
          <div className="library-filter">
            <label className="library-search">
              <Search size={18} aria-hidden />
              <Input
                type="search"
                aria-label={t('search')}
                placeholder={t('searchHint')}
                value={query}
                onChange={(event) => setQuery(event.currentTarget.value)}
              />
            </label>
            {!managing && (
              <Button disabled={locked} onClick={verify}>
                <ListChecks size={18} aria-hidden />
                {t('verify')}
              </Button>
            )}
          </div>
          {(checking || checkResult) && (
            <p role="status" className="library-check">
              {checking ? t('verifying') : checkResult}
            </p>
          )}
          {filtered?.length ? (
            <ul className="library-list">
              {filtered.map((entry) => (
                <li key={entry.id}>
                  <button
                    disabled={busy || (managing && (locked || entry.protected))}
                    onClick={() => (managing ? setTarget(entry) : open(entry))}
                  >
                    <PageThumbnail key={entry.savedAt} entry={entry} />
                    <span>
                      <strong dir="auto">
                        {language === 'zh-CN' ? entry.title.zh : entry.title.en}
                      </strong>
                      <small>
                        {entry.kind === 'public' ? t('public') : new URL(entry.url).host}
                        {' · '}
                        {entry.pages === 1 ? t('page') : t('pages', { count: entry.pages })}
                        {entry.kind === 'private' && (
                          <time dateTime={new Date(entry.savedAt).toISOString()}>
                            {t('saved', { time: savedTime.format(entry.savedAt) })}
                          </time>
                        )}
                      </small>
                      <OfflineStatus entry={entry} progress={progress[entry.id]} />
                      {entry.archived && (
                        <small>
                          {t('archived')} ·{' '}
                          {entry.copiedMarks
                            ? t('copied', { count: entry.copiedMarks })
                            : t('retained')}
                        </small>
                      )}
                      {entry.marksPending && <small>{t('marksPending')}</small>}
                      {entry.markStatus === 'conflict' && <small>{t('reviewMarks')}</small>}
                      {entry.markStatus === 'failed' && <small>{t('marksFailed')}</small>}
                    </span>
                    {managing ? (
                      <span className={entry.protected ? 'storage-lock' : 'storage-remove'}>
                        {entry.protected ? (
                          <LockKeyhole size={17} aria-hidden />
                        ) : (
                          <Trash2 size={17} aria-hidden />
                        )}
                        {entry.protected ? t('protected') : t('remove')}
                      </span>
                    ) : (
                      <ChevronRight size={18} aria-hidden />
                    )}
                  </button>
                </li>
              ))}
            </ul>
          ) : (
            <div className="library-state">
              <SearchX size={32} aria-hidden />
              <h2>{t('noMatches')}</h2>
              <Button onClick={() => setQuery('')}>{t('clear')}</Button>
            </div>
          )}
        </>
      )}
      {opening && (
        <p className="library-progress" role="status">
          {t('opening')}
        </p>
      )}
    </div>
  );
}
