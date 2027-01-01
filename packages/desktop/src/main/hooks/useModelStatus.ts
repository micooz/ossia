import { describe, describeModelError } from '@ossia/viewer/errors.ts';
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useRef, useState } from 'react';

import type { ToastKind } from '../../components/Toast.tsx';
import { useI18n } from '../../i18n.tsx';

// Large checksum reads share the WebView IPC transport with interactive commands.
// Limit only background reads. User actions and their confirmations bypass this queue.
const queued = new Set<() => Promise<void>>();
const maxConcurrentReads = 3;
let running = 0;

function startNextRead() {
  if (running >= maxConcurrentReads) return;
  const next = queued.values().next().value;
  if (!next) return;
  queued.delete(next);
  running++;
  void next().finally(() => {
    running--;
    startNextRead();
  });
}

/** The last status and controls for one independently refreshed model. */
export interface ModelControl<T> {
  status: T | null;
  busy: boolean;
  action: (
    command: string,
    args?: Record<string, unknown>,
    onChanged?: () => void,
  ) => Promise<boolean>;
}

/** Keep pending checks and results in the management window across panel switches. */
export function useModelStatus<T>(
  active: boolean,
  statusCommand: string,
  notify: (message: string, kind?: ToastKind) => void,
  interval = 1000,
): ModelControl<T> {
  const { t } = useI18n();
  const [status, setStatus] = useState<T | null>(null);
  const [busy, setBusy] = useState(false);
  const pending = useRef<symbol | null>(null);
  const visible = useRef(false);
  const lastError = useRef<string | null>(null);

  useEffect(() => {
    if (!active) return;
    visible.current = true;
    async function refresh() {
      // Verification can take several ticks. Let the original read finish.
      if (pending.current) return;
      const request = Symbol();
      pending.current = request;
      try {
        const next = await invoke<T>(statusCommand);
        if (pending.current !== request) return;
        setStatus(next);
        lastError.current = null;
      } catch (error) {
        if (pending.current !== request || !visible.current) return;
        const message = describe(error);
        if (message !== lastError.current) notify(message, 'error');
        lastError.current = message;
      } finally {
        if (pending.current === request) pending.current = null;
      }
    }
    function schedule() {
      if (pending.current) return;
      queued.add(refresh);
      startNextRead();
    }
    schedule();
    const timer = window.setInterval(schedule, interval);
    return () => {
      visible.current = false;
      queued.delete(refresh);
      window.clearInterval(timer);
    };
  }, [active, interval, notify, statusCommand]);

  async function action(command: string, args?: Record<string, unknown>, onChanged?: () => void) {
    // A user action supersedes any read started before the change.
    const request = Symbol();
    pending.current = request;
    setBusy(true);
    try {
      await invoke(command, args);
      onChanged?.();
      const next = await invoke<T>(statusCommand);
      if (pending.current === request) {
        setStatus(next);
        lastError.current = null;
      }
      return true;
    } catch (error) {
      notify(describeModelError(error, t('modelBackendIncompatible')), 'error');
      return false;
    } finally {
      if (pending.current === request) {
        pending.current = null;
        setBusy(false);
      }
    }
  }

  return { status, busy, action };
}
