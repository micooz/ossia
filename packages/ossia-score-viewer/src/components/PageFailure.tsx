import { useI18n } from '../i18n.tsx';

/** Keep raw file errors out of the printed page. */
export function PageFailure({ recovery }: { recovery?: string }) {
  const { t } = useI18n();
  return (
    <div className="score-page-error" role="alert">
      <ScoreFailureIllustration />
      <strong>{t('pageFailed')}</strong>
      <span>{recovery ?? t('pageRecovery')}</span>
    </div>
  );
}

export function ScoreFailureIllustration() {
  return (
    <svg
      aria-hidden
      viewBox="0 0 144 108"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <ellipse cx="72" cy="99" rx="52" ry="4" fill="currentColor" stroke="none" opacity=".09" />
      <g transform="rotate(-10 65 55)">
        <rect x="32" y="14" width="66" height="78" rx="6" fill="currentColor" opacity=".1" />
      </g>
      <g transform="rotate(6 72 54)">
        <path
          d="M46 9H87L105 27V85Q105 91 99 91H46Q40 91 40 85V15Q40 9 46 9Z"
          fill="var(--score-paper)"
        />
        <path d="M87 9V22Q87 27 92 27H105" />
        <path d="M50 42H94M50 48H94M50 54H94M50 60H94M50 66H94" opacity=".36" />
        <path d="M65 60V36L83 32V54" />
        <path d="M65 36L83 32V37L65 41Z" fill="currentColor" />
        <ellipse
          cx="61"
          cy="60"
          rx="4.5"
          ry="3"
          fill="currentColor"
          transform="rotate(-18 61 60)"
        />
        <ellipse
          cx="79"
          cy="54"
          rx="4.5"
          ry="3"
          fill="currentColor"
          transform="rotate(-18 79 54)"
        />
      </g>
      <circle
        cx="104"
        cy="78"
        r="17"
        fill="var(--accent)"
        stroke="var(--score-paper)"
        strokeWidth="4"
      />
      <path d="M104 70V79M104 85V85.2" stroke="var(--accent-contrast)" strokeWidth="3.5" />
    </svg>
  );
}
