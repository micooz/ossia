import { ScoreVersionLabel } from '@ossia/viewer/components/ScoreVersionSelector.tsx';

import type { Version } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';

/** Shared two-line label in the score switcher and the export menu. */
export function VersionItem(props: { version: Version } | { draft: string; hint: string }) {
  const { t } = useI18n();
  return (
    <ScoreVersionLabel
      title={'version' in props ? `${t('version')} ${props.version.seq}` : props.draft}
      summary={'version' in props ? props.version.summary || props.version.origin : props.hint}
    />
  );
}
