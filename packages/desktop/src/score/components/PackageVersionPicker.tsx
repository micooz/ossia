import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from '@ossia/viewer/components/ui/dropdown-menu.tsx';

import type { Version } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { VersionItem } from './VersionItem.tsx';

/** Select an export source without changing the version open in the editor. */
export function PackageVersionPicker({
  container,
  versions,
  value,
  onChange,
  draftAvailable,
  draftLabel,
  documentHint,
}: {
  container: HTMLDialogElement | null;
  versions: Version[];
  value: string;
  onChange: (value: string) => void;
  draftAvailable: boolean;
  draftLabel: string;
  documentHint: string;
}) {
  const { t } = useI18n();
  const selected = versions.find((v) => v.versionId === value);
  const label = selected ? `${t('version')} ${selected.seq}` : draftLabel;
  return (
    <div className="export-field">
      <span>{t('version')}</span>
      <DropdownMenu>
        <DropdownMenuTrigger
          type="button"
          className="settings-select"
          aria-label={selected ? label : `${t('version')} ${label}`}
        >
          {label}
        </DropdownMenuTrigger>
        <DropdownMenuContent
          container={container}
          align="start"
          collisionBoundary={container}
          collisionPadding={12}
          className="export-version-menu"
        >
          <DropdownMenuRadioGroup value={value} onValueChange={onChange}>
            {draftAvailable && (
              <DropdownMenuRadioItem value="draft">
                <VersionItem draft={draftLabel} hint={documentHint} />
              </DropdownMenuRadioItem>
            )}
            {versions.map((version) => (
              <DropdownMenuRadioItem key={version.versionId} value={version.versionId}>
                <VersionItem version={version} />
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
