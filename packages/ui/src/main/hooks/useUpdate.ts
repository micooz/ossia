import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useCallback, useEffect, useRef, useState } from 'react';

import type { UpdateNotes, UpdateSnapshot } from '../../generated/protocol.ts';

const UPDATE_EVENT = 'ossia://update';
const POLL_INTERVAL = 400;

function actionVersion(update: UpdateSnapshot | null) {
  if (!update?.latest) return null;
  if (!update.isDebugBuild && update.latest === update.current.replace(/^v/, '')) return null;
  if (update.state !== 'found' && update.state !== 'ready' && update.state !== 'error') return null;
  return update.latest;
}

function notesFor(update: UpdateSnapshot | null): UpdateNotes | null {
  const version = actionVersion(update);
  if (!update || !version || update.isDebugBuild) return update?.notes ?? null;
  if (update.notes?.to === version) return update.notes;
  return { from: update.current, to: version, maintenanceOnly: false, releases: [] };
}

export function useUpdate(
  native: boolean,
  onError: (message: string) => void,
  onApplyNotice: (state: 'restart_required' | 'auth_required') => void,
) {
  const [snapshot, setSnapshot] = useState<UpdateSnapshot | null>(null);
  const [dialog, setDialog] = useState<{ notes: UpdateNotes; versionChanged: boolean } | null>(
    null,
  );
  const [notesBusy, setNotesBusy] = useState(false);
  const [notesUnavailable, setNotesUnavailable] = useState(false);
  const [applying, setApplying] = useState(false);
  const poll = useRef<number | undefined>(undefined);
  const revision = useRef(0);
  const callbacks = useRef({ onError, onApplyNotice });
  callbacks.current = { onError, onApplyNotice };

  const stopPolling = useCallback(() => {
    window.clearTimeout(poll.current);
    poll.current = undefined;
  }, []);

  const receive = useCallback(
    (current: UpdateSnapshot) => {
      setSnapshot(current);
      // Keep the new notes through subsequent checks while the dialog stays open.
      const version = actionVersion(current);
      if (version && !current.isDebugBuild) {
        setDialog((open) => {
          if (!open || open.notes.to === version) return open;
          const notes = notesFor(current);
          return notes ? { notes, versionChanged: true } : open;
        });
      }
      stopPolling();
      if (
        current.state !== 'checking' &&
        current.state !== 'downloading' &&
        current.state !== 'installing'
      ) {
        return;
      }
      poll.current = window.setTimeout(() => {
        const requested = revision.current;
        void invoke<UpdateSnapshot>('update_state')
          .then((next) => {
            if (requested !== revision.current) return;
            receive(next);
          })
          .catch((error) => callbacks.current.onError(String(error)));
      }, POLL_INTERVAL);
    },
    [stopPolling],
  );

  const refresh = useCallback(async () => {
    if (!native) return;
    try {
      const requested = revision.current;
      const next = await invoke<UpdateSnapshot>('update_state');
      if (requested !== revision.current) return;
      receive(next);
    } catch (error) {
      callbacks.current.onError(String(error));
    }
  }, [native, receive]);

  useEffect(() => {
    if (!native) return;
    let live = true;
    let dispose: (() => void) | undefined;
    void listen<UpdateSnapshot>(UPDATE_EVENT, (event) => {
      if (!live) return;
      revision.current += 1;
      receive(event.payload);
    }).then((unlisten) => {
      if (live) dispose = unlisten;
      else unlisten();
    });
    void refresh();
    return () => {
      live = false;
      dispose?.();
      stopPolling();
    };
  }, [native, refresh, stopPolling, receive]);

  const run = useCallback(
    async (
      ...[command, args]:
        | ['update_check' | 'release_notes' | 'update_cancel']
        | ['update_apply', { confirmedVersion: string }]
    ) => {
      try {
        const requested = ++revision.current;
        const next = await invoke<UpdateSnapshot>(command, args);
        if (requested === revision.current) {
          receive(next);
        }
        return next;
      } catch (error) {
        callbacks.current.onError(String(error));
        return null;
      }
    },
    [receive],
  );

  const target = actionVersion(snapshot);
  const busy =
    applying ||
    notesBusy ||
    snapshot?.state === 'checking' ||
    snapshot?.state === 'downloading' ||
    snapshot?.state === 'installing';

  async function openNotes() {
    if (notesBusy) return;
    let current = snapshot;
    if (!current?.notes || (target && !current.isDebugBuild && current.notes.to !== target)) {
      setNotesBusy(true);
      current = (await run('release_notes')) ?? current;
      setNotesBusy(false);
    }
    const notes = notesFor(current);
    setNotesUnavailable(!notes);
    if (notes) setDialog({ notes, versionChanged: false });
  }

  async function apply(confirmedVersion: string) {
    if (busy) return;
    setApplying(true);
    const next = await run('update_apply', { confirmedVersion });
    setApplying(false);
    if (next?.state === 'restart_required' || next?.state === 'auth_required') {
      setDialog(null);
      callbacks.current.onApplyNotice(next.state);
      return;
    }
    if (next?.error) callbacks.current.onError(next.error);
    // A recheck may have found another release. Its notes need a new confirmation.
    const nextVersion = actionVersion(next);
    if (nextVersion && nextVersion !== confirmedVersion && !next?.isDebugBuild) {
      const notes = notesFor(next);
      if (notes) setDialog({ notes, versionChanged: true });
    }
  }

  function action() {
    if (busy) return;
    if (!target) void run('update_check');
    else if (snapshot?.isDebugBuild) void apply(target);
    else void openNotes();
  }

  return {
    snapshot,
    busy,
    actionable: !!target,
    action,
    cancel: () => run('update_cancel'),
    openNotes,
    notesBusy,
    notesUnavailable,
    notes: dialog?.notes,
    versionChanged: !!dialog?.versionChanged,
    closeNotes: () => setDialog(null),
    confirm:
      target && dialog?.notes.to === target && !snapshot?.isDebugBuild && !busy
        ? () => void apply(target)
        : undefined,
  };
}
