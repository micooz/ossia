import type { MusicXmlDiagnostic, MusicXmlWarningKind } from '../../generated/protocol.ts';
import { useI18n, type MessageKey } from '../../i18n.tsx';

const warningKeys = {
  slur: 'musicXmlSlur',
  'terminal-grace': 'musicXmlTerminalGrace',
  articulation: 'musicXmlArticulation',
  fingering: 'musicXmlFingering',
  breath: 'musicXmlBreath',
  'trill-line': 'musicXmlTrill',
  glissando: 'musicXmlGlissando',
  words: 'musicXmlWords',
  'layout-break': 'musicXmlLayoutBreak',
  rehearsal: 'musicXmlRehearsal',
  other: 'musicXmlOther',
} satisfies Record<MusicXmlWarningKind, MessageKey>;

export function MusicXmlWarnings({ diagnostics }: { diagnostics: MusicXmlDiagnostic[] }) {
  const { t } = useI18n();
  if (!diagnostics.length) return <span>{t('musicXmlWarning')}</span>;

  // Two unmatched endpoints may describe one slur. Count diagnostics only in the details.
  const messages = new Set(diagnostics.map(({ kind }) => warningKeys[kind] ?? warningKeys.other));
  return (
    <div className="export-musicxml-diagnostics">
      <strong>{t('musicXmlLosses')}</strong>
      <ul>
        {[...messages].map((key) => (
          <li key={key}>{t(key)}</li>
        ))}
      </ul>
      <details>
        <summary>{t('musicXmlTechnicalDetails', { count: diagnostics.length })}</summary>
        <ul>
          {diagnostics.map(({ message }, index) => (
            <li key={index}>{message}</li>
          ))}
        </ul>
      </details>
    </div>
  );
}
