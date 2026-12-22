import { QRCodeSVG } from 'qrcode.react';

import { useI18n } from '../i18n.tsx';

import './score-qr-panel.css';

function isLoopbackHost(hostname: string) {
  const normalized = hostname.toLowerCase().replace(/^\[|\]$/g, '');
  return normalized === 'localhost' || normalized === '::1' || normalized.startsWith('127.');
}

/** Builds a link that another device can use to open this score. */
export function lanScoreUrl(webBaseUrl: string | null, documentId: string | null) {
  if (!webBaseUrl || !documentId) return null;
  try {
    const base = new URL(webBaseUrl);
    if (!['http:', 'https:'].includes(base.protocol) || isLoopbackHost(base.hostname)) return null;
    const url = new URL('/scores', base);
    url.searchParams.set('documentId', documentId);
    return url.toString();
  } catch {
    return null;
  }
}

/** Shared content for the library preview and the score toolbar popover. */
export function ScoreQrPanel({ url }: { url: string }) {
  const { t } = useI18n();
  return (
    <>
      <div
        className="score-qr-panel-code"
        role="img"
        aria-label={t('qrCodeLabel', { url })}
        data-qr-url={url}
      >
        <QRCodeSVG
          value={url}
          size={192}
          level="M"
          marginSize={2}
          bgColor="#ffffff"
          fgColor="#111111"
        />
      </div>
      <p>{t('qrCodeSameNetwork')}</p>
    </>
  );
}
