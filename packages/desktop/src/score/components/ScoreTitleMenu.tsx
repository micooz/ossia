import { ScoreTitleSelector } from '@ossia/viewer/components/ScoreTitleSelector.tsx';
import { DropdownMenuItem } from '@ossia/viewer/components/ui/dropdown-menu.tsx';
import { describe } from '@ossia/viewer/errors.ts';
import { LoaderCircle } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import type { DocumentSummary } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import type { Api } from '../utils/api.ts';
import { scoreHref } from '../utils/endpoint.ts';

function byUpdatedAtDescending(left: DocumentSummary, right: DocumentSummary) {
  return Date.parse(right.updatedAt) - Date.parse(left.updatedAt);
}

export function ScoreTitleMenu({
  api,
  documentId,
  title,
  onSelect,
}: {
  api: Api;
  documentId: string;
  title: string;
  onSelect: (documentId: string) => void;
}) {
  const { t } = useI18n();
  const [open, setOpen] = useState(false);
  const [documents, setDocuments] = useState<DocumentSummary[] | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [attempt, setAttempt] = useState(0);
  const loadedDocuments = useRef<DocumentSummary[] | null>(null);

  useEffect(() => {
    if (!open) return;
    let live = true;
    setLoading(true);
    setError('');
    api
      .documents()
      .then((items) => {
        if (live) {
          const sorted = items.toSorted(byUpdatedAtDescending);
          loadedDocuments.current = sorted;
          setDocuments(sorted);
        }
      })
      .catch((reason) => {
        if (live && loadedDocuments.current === null) setError(describe(reason));
      })
      .finally(() => {
        if (live) setLoading(false);
      });
    return () => {
      live = false;
    };
  }, [api, attempt, open]);

  return (
    <ScoreTitleSelector
      title={title}
      selectedId={documentId}
      items={
        documents?.map(({ documentId, title }) => ({
          id: documentId,
          title,
          href: scoreHref(documentId),
        })) ?? []
      }
      open={open}
      onOpenChange={setOpen}
      onSelect={(item) => onSelect(item.id)}
    >
      {!documents && loading ? (
        <div className="score-title-loading-item" role="status">
          <LoaderCircle className="score-title-loading-spinner" aria-hidden="true" size={15} />
          <span>{t('loading')}</span>
        </div>
      ) : null}
      {error && (
        <>
          <p className="score-title-error" role="alert">
            {t('scoreListFailed', { error })}
          </p>
          <DropdownMenuItem
            className="score-title-retry-item"
            onSelect={() => setAttempt((value) => value + 1)}
          >
            <span className="ui-menu-item-title">{t('retry')}</span>
          </DropdownMenuItem>
        </>
      )}
    </ScoreTitleSelector>
  );
}
