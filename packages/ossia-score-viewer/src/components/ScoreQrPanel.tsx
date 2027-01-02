import { QRCodeSVG } from 'qrcode.react';

import { useI18n } from '../i18n.tsx';

import './score-qr-panel.css';

/** Shared content for the library preview and the score toolbar popover. */
export function ScoreQrPanel({
  url,
  publicLink,
  fromDevice,
}: {
  url: string;
  fromDevice?: boolean;
  publicLink?: boolean;
}) {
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
      <p>
        {t(publicLink ? 'qrCodePublic' : fromDevice ? 'qrCodeSourceNetwork' : 'qrCodeSameNetwork')}
      </p>
    </>
  );
}
