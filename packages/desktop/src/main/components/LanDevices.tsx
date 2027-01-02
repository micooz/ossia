import { invoke } from '@tauri-apps/api/core';
import { MonitorSmartphone, QrCode, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { lanLibraryUrl, ScoreQrPanel } from '../../components/ScoreQrPanel.tsx';
import { useI18n } from '../../i18n.tsx';
import { openDialog } from '../utils/dialog.ts';

import './lan-devices.css';

interface LanSnapshot {
  enabled: boolean;
  name: string;
  devices: { id: string; name: string; lastSeen: number }[];
}

type Change = {
  action: 'revoke' | 'rename';
  value: string;
};

function useLanDevices() {
  const [state, setState] = useState<LanSnapshot>();
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const generation = useRef(0);
  const writing = useRef(false);

  async function load(change: Change | null) {
    if (writing.current) return false;
    const request = ++generation.current;
    if (change) {
      writing.current = true;
      setBusy(true);
      setFailed(false);
    }
    try {
      const next = await invoke<LanSnapshot>('management_lan', { change });
      if (request !== generation.current) return false;
      setState(next.enabled ? next : undefined);
      if (!change) setFailed(false);
      return true;
    } catch {
      if (request === generation.current) {
        setFailed(true);
        if (!change) setState(undefined);
      }
      return false;
    } finally {
      if (change) {
        writing.current = false;
        setBusy(false);
      }
    }
  }
  useEffect(() => {
    let disposed = false;
    let timer: number;
    async function poll() {
      await load(null);
      if (!disposed) timer = window.setTimeout(poll, 1800);
    }
    void poll();
    return () => {
      disposed = true;
      ++generation.current;
      clearTimeout(timer);
    };
  }, []);
  return { state, busy, failed, change: load };
}

export function LibraryCode({ url }: { url: string }) {
  const { t } = useI18n();
  const ref = useRef<HTMLDialogElement>(null);
  const [visible, setVisible] = useState(false);
  const address = lanLibraryUrl(url);
  if (!address) return null;
  return (
    <>
      <button
        type="button"
        className="icon-button"
        aria-label={t('lanQr')}
        title={t('lanQr')}
        onClick={() => {
          if (!ref.current) return;
          setVisible(true);
          openDialog(ref.current);
        }}
      >
        <QrCode aria-hidden />
      </button>
      <dialog
        className="service-dialog lan-dialog"
        ref={ref}
        aria-label={t('lanQr')}
        onClose={() => setVisible(false)}
      >
        <div className="dialog-heading">
          <h2>{t('lanQr')}</h2>
          <button
            type="button"
            className="icon-button"
            aria-label={t('close')}
            onClick={() => ref.current?.close()}
          >
            <X />
          </button>
        </div>
        <div className="lan-request">
          {visible && <ScoreQrPanel url={address} />}
          <span className="setting-note">{address}</span>
        </div>
      </dialog>
    </>
  );
}

export function LanSettings() {
  const lan = useLanDevices();
  const { t } = useI18n();
  const [draft, setDraft] = useState<string>();

  const { state } = lan;
  const name = draft?.trim();
  const tooLong = !!name && new TextEncoder().encode(name).length > 63;
  const invalid = draft !== undefined && (!name || tooLong);
  if (!state)
    return lan.failed ? (
      <div className="settings-row" role="alert">
        {t('lanError')}
      </div>
    ) : null;
  return (
    <>
      <form
        className="settings-row"
        onSubmit={async (event) => {
          event.preventDefault();
          if (!name || name === state.name || invalid || lan.busy) return;
          if (await lan.change({ action: 'rename', value: name })) setDraft(undefined);
        }}
      >
        <div className="setting-copy">
          <label className="setting-label" htmlFor="lan-name">
            {t('lanName')}
          </label>
          {invalid && (
            <span className="setting-note" data-tone="danger" id="lan-name-error" role="alert">
              {t(tooLong ? 'lanNameTooLong' : 'lanNameRequired')}
            </span>
          )}
        </div>
        <input
          id="lan-name"
          aria-invalid={invalid}
          aria-describedby={invalid ? 'lan-name-error' : undefined}
          className="ui-input lan-name"
          maxLength={63}
          disabled={lan.busy}
          onKeyDown={(event) => {
            if (event.key === 'Escape') setDraft(undefined);
          }}
          value={draft ?? state.name}
          onChange={(event) => setDraft(event.target.value)}
        />
        {draft !== undefined && name !== state.name && (
          <div className="action-row">
            <button type="submit" disabled={lan.busy || invalid}>
              {t('lanSave')}
            </button>
          </div>
        )}
      </form>
      <div className="settings-row lan-devices" role="group" aria-labelledby="lan-devices-label">
        <div className="lan-device-count">
          <span className="setting-label" id="lan-devices-label">
            {state.devices.length
              ? t('lanDevicesCount', { count: state.devices.length })
              : t('lanDevices')}
          </span>
          {state.devices.length === 0 && <span className="setting-note">{t('lanNone')}</span>}
        </div>
        {state.devices.map((device) => (
          <LanDevice
            key={device.id}
            device={device}
            busy={lan.busy}
            revoke={() => void lan.change({ action: 'revoke', value: device.id })}
          />
        ))}
      </div>
      {lan.failed && (
        <div role="alert" className="settings-row">
          {t('lanError')}
        </div>
      )}
    </>
  );
}

function LanDevice({
  device,
  busy,
  revoke,
}: {
  device: LanSnapshot['devices'][number];
  busy: boolean;
  revoke: () => void;
}) {
  const { language, t } = useI18n();
  const [confirming, setConfirming] = useState(false);
  useEffect(() => {
    if (!confirming) return;
    const cancel = () => setConfirming(false);
    window.addEventListener('blur', cancel);
    return () => window.removeEventListener('blur', cancel);
  }, [confirming]);
  return (
    <div className="lan-device">
      <MonitorSmartphone aria-hidden />
      <div className="setting-copy">
        <span className="setting-label" dir="auto">
          {device.name}
        </span>
        <span className="setting-note">
          {confirming
            ? t('lanRevokeHint')
            : t('lanLastSeen', { time: new Date(device.lastSeen).toLocaleString(language) })}
        </span>
      </div>
      <div className="action-row">
        <button
          type="button"
          className={confirming ? 'danger' : undefined}
          disabled={busy}
          onBlur={() => setConfirming(false)}
          onKeyDown={(event) => {
            if (event.key === 'Escape') setConfirming(false);
          }}
          onClick={(event) => {
            if (confirming) {
              setConfirming(false);
              revoke();
            } else {
              event.currentTarget.focus();
              setConfirming(true);
            }
          }}
        >
          {t(confirming ? 'lanConfirmRevoke' : 'lanRevoke')}
        </button>
      </div>
    </div>
  );
}
