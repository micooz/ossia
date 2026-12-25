import { Button } from '@ossia/viewer/components/ui/button.tsx';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from '@ossia/viewer/components/ui/dropdown-menu.tsx';
import { TooltipHint } from '@ossia/viewer/components/ui/tooltip.tsx';
import { ChevronDown, History } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { Version } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { registerDialogFallback } from '../../polyfills.ts';
import type { Api } from '../utils/api.ts';

export function ScoreVersionMenu({
  versions,
  draftAvailable,
  editing,
  viewingVersionId,
  onViewVersion,
  onCompare,
  documentHint,
  api,
  documentId,
  onError,
  onRefresh,
}: {
  versions: Version[];
  draftAvailable: boolean;
  editing: boolean;
  viewingVersionId: string | null;
  onCompare: (value: string) => void;
  onViewVersion: (versionId: string | null) => void;
  documentHint: string;
  api: Api;
  documentId: string;
  onError: (error: unknown) => void;
  onRefresh: () => Promise<unknown>;
}) {
  const { t } = useI18n();
  const pointerSelection = useRef(false);
  const dialog = useRef<HTMLDialogElement>(null);
  const cancelButton = useRef<HTMLButtonElement>(null);
  const openingConfirmation = useRef(false);
  const [open, setOpen] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [selected, setSelected] = useState<string[]>([]);
  const [deleting, setDeleting] = useState(false);
  const [deleteError, setDeleteError] = useState(false);
  useEffect(() => {
    const element = dialog.current;
    if (!element) return;
    registerDialogFallback(element);
    if (confirming && !element.open) element.showModal();
    if (!confirming && element.open) element.close();
  }, [confirming]);
  useEffect(() => {
    setOpen(false);
    setConfirming(false);
    setSelected([]);
    setDeleteError(false);
  }, [documentId]);
  useEffect(() => {
    if (confirming) cancelButton.current?.focus();
  }, [confirming]);
  const activeVersion = versions.find((version) => version.versionId === viewingVersionId);
  const latestVersion = versions.reduce<Version | null>(
    (latest, version) => (!latest || version.seq > latest.seq ? version : latest),
    null,
  );
  const draftLabel = editing ? t('editingDraft') : t('currentDraft');
  const versionLabel = activeVersion
    ? `${t('version')} ${activeVersion.seq}`
    : draftAvailable
      ? draftLabel
      : latestVersion
        ? t('currentVersion', { seq: latestVersion.seq })
        : t('version');
  const selectedVersion =
    viewingVersionId ?? (draftAvailable ? 'draft' : (latestVersion?.versionId ?? ''));
  const compareAction = (id: string, label: string) =>
    id !== selectedVersion && (
      <DropdownMenuItem
        className="version-compare"
        aria-label={t('compareWith', { label })}
        onSelect={() => onCompare(id)}
      >
        {t('compare')}
      </DropdownMenuItem>
    );
  const closeConfirmation = () => {
    setConfirming(false);
    setDeleteError(false);
    setOpen(true);
  };
  const toggleSelected = (id: string) =>
    setSelected((previous) =>
      previous.includes(id) ? previous.filter((value) => value !== id) : [...previous, id],
    );
  const deleteSelected = async () => {
    setDeleting(true);
    setDeleteError(false);
    try {
      await api.deleteVersions(documentId, selected);
      setConfirming(false);
      setSelected([]);
      await onRefresh();
    } catch (error) {
      setDeleteError(true);
      onError(error);
    } finally {
      setDeleting(false);
    }
  };

  return (
    <div
      className="score-version-control"
      data-viewing-version={activeVersion ? 'true' : undefined}
    >
      <DropdownMenu
        open={open}
        onOpenChange={(open) => {
          setOpen(open);
          if (open) pointerSelection.current = false;
          else if (!openingConfirmation.current) setSelected([]);
          openingConfirmation.current = false;
        }}
      >
        <DropdownMenuTrigger asChild>
          <TooltipHint label={versionLabel} side="bottom" suppressed={open}>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="score-version-trigger score-selector-trigger"
              aria-label={versionLabel}
            >
              <History
                className="score-version-menu-icon score-selector-menu-icon"
                aria-hidden="true"
                size={17}
              />
              <span className="score-selector-label">{versionLabel}</span>
              <ChevronDown className="score-selector-chevron" aria-hidden="true" size={15} />
            </Button>
          </TooltipHint>
        </DropdownMenuTrigger>
        <DropdownMenuContent
          align="start"
          collisionPadding={12}
          className="score-version-menu"
          onPointerDown={() => {
            pointerSelection.current = true;
          }}
          onCloseAutoFocus={(event) => {
            if (!pointerSelection.current) return;
            event.preventDefault();
            pointerSelection.current = false;
          }}
        >
          <DropdownMenuRadioGroup
            value={selectedVersion}
            onValueChange={(value) => {
              if (value === 'draft') {
                onViewVersion(null);
              } else if (value === latestVersion?.versionId && !draftAvailable) {
                onViewVersion(null);
              } else {
                onViewVersion(value);
              }
            }}
          >
            {draftAvailable && (
              <div
                className="score-version-row"
                data-comparable={selectedVersion !== 'draft' || undefined}
              >
                <DropdownMenuRadioItem value="draft">
                  <span className="ui-menu-item-title">{draftLabel}</span>
                  <span className="ui-menu-item-description">{documentHint}</span>
                </DropdownMenuRadioItem>
                {compareAction('draft', draftLabel)}
              </div>
            )}
            {versions.map((version) => (
              <div
                className="score-version-row"
                key={version.versionId}
                data-comparable={selectedVersion !== version.versionId || undefined}
                data-deletable={version.versionId !== latestVersion?.versionId ? 'true' : undefined}
                data-selected={selected.includes(version.versionId) ? 'true' : undefined}
              >
                <DropdownMenuRadioItem
                  value={version.versionId}
                  onKeyDown={(event) => {
                    if (event.key === ' ' && version.versionId !== latestVersion?.versionId) {
                      event.preventDefault();
                      event.stopPropagation();
                      toggleSelected(version.versionId);
                    }
                  }}
                >
                  <span className="ui-menu-item-title">
                    {t('version')} {version.seq}
                  </span>
                  <span className="ui-menu-item-description">
                    {version.summary || version.origin}
                  </span>
                </DropdownMenuRadioItem>
                {compareAction(version.versionId, `${t('version')} ${version.seq}`)}
                {version.versionId !== latestVersion?.versionId && (
                  <label className="score-version-checkbox">
                    <input
                      type="checkbox"
                      aria-label={t('selectVersionForDeletion', { seq: version.seq })}
                      checked={selected.includes(version.versionId)}
                      onChange={() => toggleSelected(version.versionId)}
                    />
                  </label>
                )}
              </div>
            ))}
          </DropdownMenuRadioGroup>
          {selected.length > 0 && (
            <div className="score-version-delete-footer">
              <DropdownMenuItem
                className="score-version-delete"
                onSelect={() => {
                  openingConfirmation.current = true;
                  setConfirming(true);
                }}
              >
                {t('deleteSelectedVersions', { count: selected.length })}
              </DropdownMenuItem>
            </div>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
      <dialog
        ref={dialog}
        className="confirm-dialog"
        aria-labelledby="version-manager-title"
        onCancel={(event) => {
          event.preventDefault();
          if (!deleting) closeConfirmation();
        }}
      >
        <div className="confirm-dialog-header">
          <h2 id="version-manager-title">{t('deleteVersionsTitle')}</h2>
        </div>
        <div className="confirm-dialog-body">
          <p>{t('deleteVersionsBody', { count: selected.length })}</p>
          {deleteError && <p role="alert">{t('deleteVersionsFailed')}</p>}
        </div>
        <div className="confirm-dialog-footer">
          <Button
            ref={cancelButton}
            type="button"
            variant="outline"
            disabled={deleting}
            onClick={closeConfirmation}
          >
            {t('cancel')}
          </Button>
          <Button
            type="button"
            className="confirm-dialog-submit"
            disabled={deleting || selected.length === 0}
            onClick={() => void deleteSelected()}
          >
            {t('deletePermanently')}
          </Button>
        </div>
      </dialog>
    </div>
  );
}
