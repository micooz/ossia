import { useEffect, useRef, useState } from 'react';

import {
  closeScore,
  nativeLibrary,
  openLink,
  openSaved,
  reopenScore,
  scanLink,
  type Entry,
  type Opened,
} from './bridge.ts';
import { messageKey, useI18n } from './i18n.ts';
import { ImportDialog, useImportDialog } from './library/ImportDialog.tsx';
import { LibraryPage } from './library/LibraryPage.tsx';
import { NativeLibrary } from './library/NativeLibrary.tsx';
import { ReaderNotice } from './library/OfflineStatus.tsx';
import { useLibrary } from './library/useLibrary.ts';
import { useOfflineQueue } from './library/useOfflineQueue.ts';
import { usePlaybackPreparation } from './library/usePlaybackPreparation.ts';
import { usePendingMarks } from './marks/usePendingMarks.ts';
import { EditionSwitcher, editionOptions } from './reader/EditionSwitcher.tsx';
import { Reader } from './reader/Reader.tsx';
import { ScoreSwitcher } from './reader/ScoreSwitcher.tsx';
import { useScoreUpdates } from './reader/useScoreUpdates.ts';
import { useForeground } from './useForeground.ts';

import './library/library.css';

function usesQueue(entry: Entry) {
  return nativeLibrary && !entry.archived && (!!entry.libraryId || entry.kind === 'public');
}

/** Start from the device index. Keep the displayed edition pinned during background sync. */
export default function App() {
  const { language, t } = useI18n();
  const library = useLibrary();
  const { entries, listFailed, checking, setEntries } = library;
  const [score, setScore] = useState<Opened | null>(null);
  const [returning, setReturning] = useState(false);
  const leftReader = useRef(false);
  const [pending, setPending] = useState<'scan' | 'open' | 'download' | 'dialog' | 'close' | null>(
    null,
  );
  const busy = pending !== null || checking;
  const queue = useOfflineQueue(library);
  const updates = useScoreUpdates(score, library.refresh);
  const { progress, prepare, isPreparing } = usePlaybackPreparation(
    setEntries,
    setScore,
    updates.report,
  );
  usePendingMarks(entries, score?.entry.markKey, setEntries);
  const form = useImportDialog();

  // A new revision must not replace the active render. Audio can arrive for the same edition.
  const queued = score && usesQueue(score.entry);
  const indexed = queued && entries?.find((item) => item.id === score.entry.id);
  const updated = indexed && indexed.savedAt !== score.entry.savedAt;
  useEffect(() => {
    if (!indexed || updated) return;
    setScore((current) =>
      current &&
      current.entry.id === indexed.id &&
      current.entry.savedAt === indexed.savedAt &&
      current.entry !== indexed
        ? { ...current, entry: indexed }
        : current,
    );
  }, [indexed, updated]);
  const queueError = queued ? queue.errors[score.entry.id] : undefined;
  const notice = queued
    ? queueError === 'unavailable'
      ? undefined
      : queueError
    : updates.notice?.status;

  async function preparePlayback({ entry, edition }: Opened) {
    const result = await prepare(entry, edition);
    // A missing sound or timeline may be fixed in a newer edition.
    if (result?.state === 'readable') await updates.check(entry);
  }

  useForeground(() => {
    if (!score || queued || busy || score.entry.archived || notice === 'updated') return;
    const { entry } = score;
    if (entry.offline?.state === 'readable') {
      void preparePlayback(score);
    } else if (entry.offline?.state !== 'preparing') void updates.check(entry);
  });

  async function open(target: string | Entry, reconnect = false) {
    const download = typeof target === 'string' || reconnect;
    setPending(form.dialog.current?.open ? 'dialog' : download ? 'download' : 'open');
    leftReader.current = false;
    if (nativeLibrary) form.reset();
    library.clearCheck();
    try {
      const opened =
        typeof target === 'string'
          ? await openLink(target.trim())
          : reconnect
            ? await reopenScore(target.id)
            : await openSaved(target.id);
      // A pending download from an earlier run cannot resume on an offline link.
      if (
        opened.cached &&
        opened.entry.offline?.state === 'preparing' &&
        !isPreparing(opened.entry.id)
      ) {
        opened.entry.offline = { state: 'readable', issues: [] };
      }
      await library.openedScore(opened, typeof target === 'string');
      form.dialog.current?.close();
      // A retry may finish after the user has already returned to the library.
      if (leftReader.current) {
        await closeScore(opened.edition);
        await library.refresh();
        return;
      }
      setScore(opened);
      // Pick up pending uploads from the journal the reader just left.
      if (score?.entry.markKey && !reconnect) void library.refresh();
      const offline = opened.entry.offline;
      if (download) updates.reset(opened);
      if (usesQueue(opened.entry)) {
        queue.background(opened.entry, true);
      } else if (
        !opened.entry.archived &&
        !opened.cached &&
        (offline?.state === 'preparing' || offline?.state === 'readable')
      ) {
        void preparePlayback(opened);
      } else if (!download && !opened.entry.archived) {
        void updates.check(opened.entry);
      }
    } catch (reason) {
      if (score) {
        // The picker owns failures for other scores. Keep the active score's status intact.
        if (!reconnect) throw reason;
        updates.report(score.entry, messageKey(reason));
        return;
      }
      form.failed(reason, target, reconnect);
    } finally {
      setPending(null);
    }
  }

  // Keep the pinned edition and the live score visible through the entire pop animation.
  function leaveReader() {
    setReturning(false);
    if (!score) return;
    leftReader.current = true;
    setScore(null);
    if (!pending) setPending('close');
    void closeScore(score.edition)
      .then(
        () => (score.entry.markKey ? library.refresh() : undefined),
        () => library.refresh(),
      )
      .finally(() => setPending((current) => (current === 'close' ? null : current)));
  }

  async function scan() {
    setPending('scan');
    let result;
    try {
      result = await scanLink(t('scanHint'), t('cancel'));
    } catch (reason) {
      form.failed(reason);
      return;
    } finally {
      setPending(null);
    }
    if (result !== null) await open(result);
  }

  const editions = score && editionOptions(score.entry, entries);
  return (
    <>
      {nativeLibrary ? (
        <NativeLibrary
          library={library}
          busy={busy}
          downloading={pending === 'download'}
          reading={!!score}
          returning={returning}
          onReturn={leaveReader}
          progress={progress}
          form={form}
          queue={queue}
          open={open}
        />
      ) : (
        <main
          className="mobile-library"
          hidden={!!score}
          aria-busy={busy || (!entries && !listFailed)}
        >
          <LibraryPage
            library={library}
            busy={busy}
            opening={pending === 'open' || pending === 'download'}
            progress={progress}
            scan={scan}
            open={open}
          />
          <ImportDialog form={form} open={open} busy={busy} />
        </main>
      )}
      {score && (
        <Reader
          key={score.edition}
          score={score}
          locale={language}
          versionControl={
            editions && (
              <EditionSwitcher current={score.entry} {...editions} busy={busy} onSelect={open} />
            )
          }
          switcher={
            <ScoreSwitcher current={score.entry} entries={entries} busy={busy} onSelect={open} />
          }
          status={(marks) => (
            <ReaderNotice entry={score.entry} update={updated ? 'updated' : notice}>
              {marks}
            </ReaderNotice>
          )}
          onBack={nativeLibrary ? () => setReturning(true) : leaveReader}
        />
      )}
    </>
  );
}
