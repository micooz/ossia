import type { ScoreMemorySnapshot, ViewerScore } from '@ossia/viewer';
import { closeDialog, registerDialogFallback } from '@ossia/viewer/lib/dialog.ts';
import { Check, Copy, Download, LoaderCircle, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import icon from '../assets/ossia-icon.svg';
import { offlinePackage, openScore } from './import.ts';

const messages = {
  mobile: [
    [
      '在电脑上使用 Ossia 打开',
      '复制乐谱链接，在 Mac 或 Windows 电脑的浏览器中打开，即可将乐谱导入 Ossia。',
    ],
    [
      'Open on your computer',
      'Copy this link and open it in a browser on your Mac or Windows PC to import the score into Ossia.',
    ],
  ],
  install: [
    ['没有打开 Ossia？', '请安装或更新至最新版 Ossia，然后重新打开这份乐谱。'],
    [
      'Didn’t open in Ossia?',
      'Install or update to the latest version of Ossia, then try opening this score again.',
    ],
  ],
  update: [
    ['需要更新 Ossia', '当前版本暂不支持导入这份乐谱。请更新至最新版后重试。'],
    [
      'Update Ossia',
      'This score requires a newer version of Ossia. Update to the latest version and try again.',
    ],
  ],
  offline: [
    ['仍然无法打开？', '下载后，请用 Ossia 打开 .ossia 文件。'],
    ['Still not opening?', 'Download the score, then open the .ossia file in Ossia.'],
  ],
  connect: [
    ['无法连接到 Ossia', '请允许浏览器访问本机网络，或下载乐谱后手动打开。'],
    [
      'Couldn’t connect to Ossia',
      'Allow local network access in your browser or download the score and open it in Ossia.',
    ],
  ],
  failed: [
    ['未能导入乐谱', '请在 Ossia 中查看导入状态，或下载乐谱后手动打开。'],
    [
      'Couldn’t import the score',
      'Check the import status in Ossia or download the score and open it manually.',
    ],
  ],
} as const;

type Prompt = keyof typeof messages;

function isMobile() {
  return (
    /Android|iPhone|iPad|iPod/i.test(navigator.userAgent) ||
    (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1)
  );
}

/** Website-only score action. A focus change is a hint, never proof of import. */
export function OpenInOssia({
  score,
  zh,
  read,
}: {
  score: ViewerScore;
  zh: boolean;
  read: () => Promise<ScoreMemorySnapshot>;
}) {
  const [prompt, show] = useState<Prompt>();
  const [busy, setBusy] = useState(false);
  const [saving, setSaving] = useState(false);
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState('');
  const dialog = useRef<HTMLDialogElement>(null);
  const current = useRef<AbortController | null>(null);
  useEffect(() => () => current.current?.abort(), []);
  useEffect(() => {
    const element = dialog.current;
    if (!element) return;
    registerDialogFallback(element);
    if (prompt && !element.open) element.showModal();
    if (!prompt && element.open) void closeDialog(element);
  }, [prompt]);

  function dismiss() {
    current.current?.abort();
    show(undefined);
    setBusy(false);
    setSaving(false);
  }
  async function start() {
    // Only a retry from this dialog promotes an unconfirmed launch to offline import.
    const unconfirmed = prompt ? 'offline' : 'install';
    dismiss();
    setError('');
    setCopied(false);
    if (isMobile()) return show('mobile');
    const attempt = new AbortController();
    current.current = attempt;
    const { signal } = attempt;
    setBusy(true);
    let switched = false;
    function markSwitch() {
      switched = true;
    }
    window.addEventListener('blur', markSwitch, { signal });
    document.addEventListener('visibilitychange', markSwitch, { signal });
    const hint = window.setTimeout(() => {
      if (!switched && !document.hidden && !signal.aborted) show(unconfirmed);
    }, 2000);
    let deadline = window.setTimeout(() => {
      attempt.abort();
      setBusy(false);
      show(switched ? 'connect' : unconfirmed);
    }, 30000);
    signal.addEventListener(
      'abort',
      () => {
        clearTimeout(hint);
        clearTimeout(deadline);
      },
      { once: true },
    );
    try {
      const outcome = await openScore(score, read, signal, () => {
        if (signal.aborted) return;
        clearTimeout(hint);
        clearTimeout(deadline);
        show(undefined);
        deadline = window.setTimeout(() => {
          attempt.abort();
          setBusy(false);
          show('failed');
        }, 185000);
      });
      if (!signal.aborted)
        show(outcome === 'unconfirmed' ? (switched ? 'connect' : unconfirmed) : outcome);
    } catch {
      if (!signal.aborted) show('connect');
    } finally {
      if (!signal.aborted) setBusy(false);
      attempt.abort();
    }
  }

  async function save() {
    // Stop polling before packaging so a late reply cannot replace the dialog.
    current.current?.abort();
    const attempt = new AbortController();
    current.current = attempt;
    setBusy(false);
    setSaving(true);
    setError('');
    try {
      const file = await offlinePackage(score, await read());
      if (attempt.signal.aborted) return;
      const url = URL.createObjectURL(file);
      const a = document.createElement('a');
      a.href = url;
      a.download = score.slug + '.ossia';
      a.click();
      setTimeout(() => URL.revokeObjectURL(url), 60000);
      dismiss();
    } catch {
      if (attempt.signal.aborted) return;
      setError(
        zh
          ? '无法生成离线文件，请刷新乐谱页后重试。'
          : 'Couldn’t create the offline file. Reload the score and try again.',
      );
    } finally {
      if (!attempt.signal.aborted) setSaving(false);
    }
  }
  async function copy() {
    try {
      await navigator.clipboard.writeText(new URL(location.pathname, location.origin).href);
      setCopied(true);
      setError('');
    } catch {
      setError(
        zh ? '请从浏览器地址栏复制链接。' : 'Copy the link from your browser’s address bar.',
      );
    }
  }
  const [title, description] = messages[prompt ?? 'install'][zh ? 0 : 1];
  const retryFirst = prompt === 'connect' || prompt === 'failed';
  const install = prompt === 'install' || prompt === 'update';
  const retry = (
    <button
      className={retryFirst ? 'import-primary' : 'import-link'}
      disabled={saving}
      onClick={start}
    >
      {install ? (zh ? '重新打开' : 'Open again') : zh ? '重试' : 'Retry'}
    </button>
  );
  return (
    <>
      <button className="open-in-ossia" onClick={start} disabled={busy} aria-busy={busy}>
        <span aria-hidden={busy}>
          <img src={icon} width={24} height={24} alt="" />
          {zh ? '在 Ossia 中打开' : 'Open in Ossia'}
        </span>
        <span aria-hidden={!busy}>
          {busy && <LoaderCircle size={20} aria-hidden />}
          {zh ? '正在打开…' : 'Opening…'}
        </span>
      </button>
      <dialog
        ref={dialog}
        className="import-dialog"
        aria-labelledby="import-title"
        aria-describedby="import-desc"
        onCancel={(event) => {
          event.preventDefault();
          dismiss();
        }}
      >
        <button
          className="shared-dialog-close"
          aria-label={zh ? '关闭' : 'Close'}
          onClick={dismiss}
        >
          <X size={16} />
        </button>
        <img src={icon} alt="" width={56} height={56} />
        <h2 id="import-title">{title}</h2>
        <p id="import-desc">{description}</p>
        {prompt === 'mobile' ? (
          <>
            <button className="import-primary" onClick={copy} aria-live="polite">
              {copied ? <Check size={16} /> : <Copy size={16} />}
              {copied ? (zh ? '已复制' : 'Copied') : zh ? '复制乐谱链接' : 'Copy score link'}
            </button>
            <a className="import-link" href="../../">
              {zh ? '了解 Ossia' : 'About Ossia'}
            </a>
          </>
        ) : (
          <>
            {retryFirst && retry}
            {install ? (
              <a className="import-primary" href="../../download/" target="_blank" rel="noopener">
                <Download size={16} aria-hidden />
                {zh ? '下载最新版 Ossia' : 'Download the latest Ossia'}
              </a>
            ) : (
              <button
                className={retryFirst ? 'import-link' : 'import-primary'}
                disabled={saving}
                onClick={save}
              >
                <Download size={16} aria-hidden />
                {saving
                  ? zh
                    ? '正在打包…'
                    : 'Preparing…'
                  : zh
                    ? '下载乐谱文件'
                    : 'Download score file'}
              </button>
            )}
            {!retryFirst && retry}
          </>
        )}
        {error && <p role="alert">{error}</p>}
      </dialog>
    </>
  );
}
