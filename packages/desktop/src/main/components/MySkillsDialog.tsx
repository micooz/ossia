import { Trash2, X } from 'lucide-react';
import type { RefObject } from 'react';

import type { BuiltinSkillExample, CustomSkill, SkillsSnapshot } from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { cancelDialog, closeDialog } from '../utils/dialog.ts';

export function MySkillsDialog({
  dialogRef,
  snapshot,
  cases,
  busy,
  deleting,
  onClosed,
  onEdit,
  onToggle,
  onRemove,
}: {
  dialogRef: RefObject<HTMLDialogElement | null>;
  snapshot: SkillsSnapshot | null;
  cases: BuiltinSkillExample[];
  busy: boolean;
  deleting: string | null;
  onClosed: () => void;
  onEdit: (skill: CustomSkill, builtin: boolean, label: string, invoker: HTMLButtonElement) => void;
  onToggle: (name: string, enabled: boolean) => void;
  onRemove: (name: string, builtin: boolean) => void;
}) {
  const { t, language } = useI18n();
  return (
    <dialog
      ref={dialogRef}
      className="service-dialog skills-my-dialog"
      aria-labelledby="skills-my-title"
      onCancel={cancelDialog}
      onClose={onClosed}
    >
      <div className="dialog-heading">
        <h2 id="skills-my-title" tabIndex={-1} autoFocus>
          {t('skillsMine')}
        </h2>
        <button
          type="button"
          className="icon-button"
          aria-label={t('close')}
          onClick={() => dialogRef.current && void closeDialog(dialogRef.current)}
        >
          <X />
        </button>
      </div>
      <div
        className={`dialog-content${snapshot && (snapshot.added.length > 0 || snapshot.custom.length > 0) ? ' skills-content-with-hint' : ''}`}
      >
        {snapshot && (snapshot.added.length > 0 || snapshot.custom.length > 0) && (
          <p className="page-description skills-agent-hint">{t('skillsMineAgentHint')}</p>
        )}
        {snapshot && snapshot.added.length === 0 && snapshot.custom.length === 0 ? (
          <div className="skills-empty">
            <svg className="skills-empty-art" viewBox="0 0 120 88" fill="none" aria-hidden="true">
              <ellipse cx="60" cy="78" rx="42" ry="5" fill="var(--line)" />
              <path
                d="M22 28a6 6 0 0 1 6-6h20l6 6h38a6 6 0 0 1 6 6v33a6 6 0 0 1-6 6H28a6 6 0 0 1-6-6V28Z"
                fill="var(--line)"
              />
              <rect
                x="40"
                y="13"
                width="40"
                height="48"
                rx="4"
                fill="var(--surface)"
                stroke="var(--muted)"
                strokeOpacity=".45"
              />
              <path
                d="M48 26h16M48 32h24M48 38h19"
                stroke="var(--muted)"
                strokeOpacity=".5"
                strokeWidth="1.2"
              />
              <path
                d="M20 44a5 5 0 0 1 5-5h70a5 5 0 0 1 5 5l-5 23a7 7 0 0 1-7 6H32a7 7 0 0 1-7-6l-5-23Z"
                fill="var(--surface)"
                stroke="var(--muted)"
                strokeOpacity=".45"
                strokeWidth="1.5"
              />
              <path
                d="m88 13 1.7 4.3L94 19l-4.3 1.7L88 25l-1.7-4.3L82 19l4.3-1.7L88 13ZM30 14l1.1 2.9L34 18l-2.9 1.1L30 22l-1.1-2.9L26 18l2.9-1.1L30 14Z"
                fill="var(--accent)"
              />
            </svg>
            <p className="page-description">{t('skillsEmpty')}</p>
          </div>
        ) : (
          <ul className="skills-list">
            {[
              ...(snapshot?.custom ?? []).map((skill) => ({
                skill,
                builtin: false,
                label: skill.title ?? skill.name,
              })),
              ...(snapshot?.builtin ?? []).map((skill) => ({
                skill,
                builtin: true,
                label:
                  skill.title ??
                  cases.find((item) => item.id === skill.name)?.title[language] ??
                  skill.name,
              })),
            ].map(({ skill, builtin, label }) => (
              <li key={skill.name}>
                <button
                  type="button"
                  className="skills-custom-description"
                  disabled={busy}
                  onClick={(event) => onEdit(skill, builtin, label, event.currentTarget)}
                >
                  <strong>{label}</strong>
                  <span>
                    {builtin && skill.description === skill.defaultDescription
                      ? (cases.find((item) => item.id === skill.name)?.description[language] ??
                        skill.description)
                      : skill.description}
                  </span>
                </button>
                <button
                  type="button"
                  className={`score-icon-button score-delete-button${deleting === skill.name ? ' is-confirming' : ''}`}
                  aria-label={`${t(deleting === skill.name ? 'confirmDelete' : 'skillsDelete')} ${label}`}
                  disabled={busy}
                  onClick={() => onRemove(skill.name, builtin)}
                >
                  <Trash2 />
                  {deleting === skill.name && <span>{t('confirmDelete')}</span>}
                </button>
                <button
                  type="button"
                  className="switch"
                  role="switch"
                  aria-label={label}
                  aria-checked={skill.enabled}
                  disabled={busy}
                  onClick={() => onToggle(skill.name, !skill.enabled)}
                >
                  <span />
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </dialog>
  );
}
