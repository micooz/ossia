import * as Popover from '@radix-ui/react-popover';
import { ChevronDown, LoaderCircle } from 'lucide-react';

import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '../../components/ui/tooltip.tsx';
import type {
  AgentIntegration,
  AgentNotice,
  AgentProblem,
  AgentsSnapshot,
} from '../../generated/protocol.ts';
import { useI18n } from '../../i18n.tsx';
import { agentIcon, displayPath, noticeKeys, stateKeys } from '../types.ts';
import { AgentGuideDialog } from './AgentGuideDialog.tsx';

function AgentDetailStatus({ label, messages }: { label: string; messages: string[] }) {
  if (messages.length === 0) return <span>{label}</span>;
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button type="button" className="agent-detail-status">
          {label}
        </button>
      </TooltipTrigger>
      <TooltipContent side="bottom" align="end">
        {messages.map((message, index) => (
          <div key={index}>{message}</div>
        ))}
      </TooltipContent>
    </Tooltip>
  );
}

export function AgentsPage({
  native,
  agents,
  loadError,
  list,
  busy,
  selected,
  pendingAgents,
  problems,
  onToggle,
  onRetry,
}: {
  native: boolean;
  agents: AgentsSnapshot | null;
  loadError: string;
  list: AgentIntegration[];
  busy: boolean;
  selected: string | null;
  pendingAgents: string[];
  problems: AgentProblem[];
  onToggle: (agent: AgentIntegration) => void;
  onRetry: (agent: AgentIntegration) => void;
}) {
  const { t } = useI18n();
  function noticeText(notice: AgentNotice) {
    return t(
      noticeKeys[notice.kind],
      notice.kind === 'restart-session' ? { agent: notice.agent } : {},
    );
  }
  function instanceName(agent: AgentIntegration) {
    return list.some((item) => item.id !== agent.id && item.name === agent.name)
      ? `${agent.name} · ${displayPath(agent.configRoot)}`
      : agent.name;
  }
  const groups = new Map<string, AgentIntegration[]>();
  for (const agent of list) {
    if (!agent.instanceGroup) continue;
    const members = groups.get(agent.instanceGroup);
    if (members) members.push(agent);
    else groups.set(agent.instanceGroup, [agent]);
  }
  function renderChip(agent: AgentIntegration, grouped: boolean) {
    const icon = grouped ? null : agentIcon(agent);
    const on =
      !agent.pendingRemoval &&
      (agent.hosts.length > 0 ? agent.managed : agent.installed && agent.enabled);
    const conflict = !agent.pendingRemoval && agent.state === 'conflict';
    const status = agent.pendingRemoval ? t('agentRemovalPending') : t(stateKeys[agent.state]);
    const instanceTitle = instanceName(agent);
    const directory = displayPath(agent.configRoot).split(/[\\/]/).pop();
    const label = grouped ? directory || agent.id : agent.name;
    const actionName = grouped ? instanceTitle : agent.name;
    const chip = (
      <button
        key={agent.id}
        className={[
          'agent-chip',
          on ? 'is-on' : '',
          `is-${agent.pendingRemoval ? 'broken' : agent.state}`,
          agent.conflicts.length > 0 ? 'has-conflict' : '',
          selected === agent.id ? 'is-selected' : '',
        ]
          .filter(Boolean)
          .join(' ')}
        disabled={!native || busy || pendingAgents.includes(agent.id)}
        type="button"
        aria-pressed={agent.error && !agent.managed ? undefined : on}
        aria-disabled={agent.error && !agent.managed ? true : undefined}
        aria-busy={pendingAgents.includes(agent.id) || !!agents?.syncing}
        aria-label={
          agent.error
            ? agent.managed
              ? t('forgetAgent', { agent: actionName })
              : actionName
            : conflict
              ? t('overrideAgent', { agent: actionName })
              : on || agent.pendingRemoval
                ? t('removeAgent', { agent: actionName })
                : t('installAgent', { agent: actionName })
        }
        title={
          agent.error
            ? undefined
            : conflict
              ? `${agent.conflicts[0]?.message ?? t('agentConflict')} · ${t('agentOverrideHint')}`
              : (agent.conflicts[0]?.message ?? `${instanceTitle} · ${status}`)
        }
        onClick={() => {
          if (!agent.error || agent.managed) onToggle(agent);
        }}
      >
        {(!grouped || pendingAgents.includes(agent.id) || agents?.syncing) && (
          <span className="agent-chip-icon" aria-hidden="true">
            {pendingAgents.includes(agent.id) || agents?.syncing ? (
              <LoaderCircle className="spinner" />
            ) : icon?.monochrome ? (
              <span
                className="agent-monochrome-icon"
                style={{
                  maskImage: `url("${icon.src}")`,
                  WebkitMaskImage: `url("${icon.src}")`,
                }}
              />
            ) : icon ? (
              <img src={icon.src} alt="" draggable={false} />
            ) : (
              agent.name.slice(0, 1)
            )}
          </span>
        )}
        <span className="agent-chip-name">{label}</span>
        <span className="agent-chip-state">{status}</span>
      </button>
    );
    return agent.error ? (
      <Tooltip key={agent.id}>
        <TooltipTrigger asChild>{chip}</TooltipTrigger>
        <TooltipContent side="bottom" align="start">
          {agent.error}
          {agent.managed && <> · {t('forgetAgentHint')}</>}
        </TooltipContent>
      </Tooltip>
    ) : (
      chip
    );
  }
  const recovery = list.filter(
    (agent) =>
      agent.pendingRemoval ||
      (!agent.error &&
        !agent.conflicts.length &&
        (agent.state === 'broken' ||
          (agent.state === 'available' && problems.some((p) => p.agentId === agent.id))) &&
        !agent.hosts.some((host) => host.state === 'disabled') &&
        (!agent.hosts.length ||
          agent.hosts.some((host) => host.state !== 'installed' || host.error) ||
          agent.syncError)),
  );
  const connected = list
    .filter(
      (agent) =>
        agent.installed ||
        ((agent.hosts?.length ?? 0) > 0 &&
          (agent.managed || agent.state === 'conflict' || agent.hosts.some((host) => host.error))),
    )
    .sort((left, right) => {
      const order = agents?.connectionOrder ?? [];
      const leftIndex = order.indexOf(left.id);
      const rightIndex = order.indexOf(right.id);
      return (
        (leftIndex < 0 ? order.length : leftIndex) - (rightIndex < 0 ? order.length : rightIndex)
      );
    });
  return (
    <section className="page-section" aria-labelledby="agents-title">
      <div className="page-intro">
        <h1 id="agents-title">{t('agentTitle')}</h1>
        <p>{t('agentDescription')}</p>
      </div>
      <section
        className="settings-list agent-list"
        aria-busy={native && agents === null && !loadError}
      >
        {list.length > 0 && (
          <>
            <div className="agent-heading">
              <div>
                <h2>{t('supportedAgents')}</h2>
              </div>
            </div>
            <TooltipProvider>
              <div className="agent-strip">
                {list.map((agent) => {
                  const members = agent.instanceGroup && groups.get(agent.instanceGroup);
                  if (!members || members.length < 2) return renderChip(agent, false);
                  if (members[0] !== agent) return null;
                  const icon = agentIcon(agent);
                  const count = members.filter(
                    (item) => !item.pendingRemoval && item.installed && item.enabled,
                  ).length;
                  const problem = members.find(
                    (item) =>
                      item.pendingRemoval ||
                      item.error ||
                      !['installed', 'available'].includes(item.state),
                  );
                  const syncing =
                    agents?.syncing || members.some((item) => pendingAgents.includes(item.id));
                  const status = problem
                    ? problem.pendingRemoval
                      ? t('agentRemovalPending')
                      : t(stateKeys[problem.state])
                    : t(count ? 'stateInstalled' : 'stateAvailable');
                  return (
                    <Popover.Root key={agent.instanceGroup}>
                      <Popover.Trigger
                        className={`agent-chip ${problem ? 'is-broken' : count ? 'is-on' : ''}`}
                        aria-busy={!!syncing}
                      >
                        <span className="agent-chip-icon" aria-hidden="true">
                          {syncing ? (
                            <LoaderCircle className="spinner" />
                          ) : (
                            icon && <img src={icon.src} alt="" />
                          )}
                        </span>
                        <span className="agent-chip-name">{agent.name}</span>
                        <span className="agent-chip-state">
                          {status} {count}/{members.length}
                        </span>
                        <ChevronDown size={13} aria-hidden="true" />
                      </Popover.Trigger>
                      <Popover.Portal>
                        <Popover.Content
                          className="agent-instances"
                          aria-label={agent.name}
                          sideOffset={6}
                          align="start"
                          collisionPadding={10}
                        >
                          {members.map((member) => renderChip(member, true))}
                        </Popover.Content>
                      </Popover.Portal>
                    </Popover.Root>
                  );
                })}
              </div>
            </TooltipProvider>
          </>
        )}
        {agents?.syncing && <p className="hint">{t('agentSyncing')}</p>}
        {list.length === 0 && (
          <p className="hint">
            {native && agents === null && !loadError ? t('agentDetecting') : t('noAgents')}
          </p>
        )}
        {recovery.map((agent) => {
          const retrying = pendingAgents.includes(agent.id);
          const affected = agent.hosts.filter((host) => host.state !== 'installed' || host.error);
          const label = agent.pendingRemoval ? t('retryAgentRemoval') : t('retryAgentConnection');
          const target =
            !agent.pendingRemoval && affected.length === 1
              ? affected[0]!.name
              : instanceName(agent);
          return (
            <div className="agent-recovery" key={agent.id}>
              <div>
                <strong>{target}</strong>
                <span>
                  {agent.pendingRemoval
                    ? t('agentRemovalPaused')
                    : agent.syncError || affected[0]?.error || t('agentRetryHint')}
                </span>
              </div>
              <button
                type="button"
                className="secondary-button"
                aria-label={`${label} ${target}`}
                disabled={!native || busy || retrying}
                onClick={() => onRetry(agent)}
              >
                {retrying && <LoaderCircle className="spinner" aria-hidden="true" />}
                {label}
              </button>
            </div>
          );
        })}
        {problems.length > 0 && (
          <div className="agent-problems" role="alert">
            {problems.map((problem) => {
              const agent = list.find((item) => item.id === problem.agentId);
              return (
                <p key={`${problem.agentId}:${problem.message}`}>
                  {agent?.instanceGroup ? instanceName(agent) : problem.agentId}: {problem.message}
                </p>
              );
            })}
          </div>
        )}
      </section>
      {connected.length > 0 && (
        <TooltipProvider>
          <details className="agent-details" open>
            <summary>
              <ChevronDown aria-hidden="true" />
              {t('integrationDetails')}
            </summary>
            <div className="agent-details-card">
              {connected.map((agent) =>
                agent.hosts.length > 0 ? (
                  agent.hosts.map((host) => (
                    <article
                      className={`agent-detail is-${host.state}${selected === agent.id ? ' is-selected' : ''}`}
                      key={`${agent.id}:${host.name}`}
                    >
                      <div className="agent-detail-head">
                        <strong>{host.name}</strong>
                        <AgentDetailStatus
                          label={t(stateKeys[host.state])}
                          messages={[
                            ...(host.error ? [host.error] : []),
                            ...host.conflicts.map((item) => `${item.target}: ${item.message}`),
                          ]}
                        />
                      </div>
                      <dl>
                        <dt>{t('agentVersion')}</dt>
                        <dd>{host.version || t('unavailable')}</dd>
                        <dt>{t('integrationMethod')}</dt>
                        <dd>
                          {host.method === 'plugin'
                            ? t('localPlugin')
                            : host.method === 'skill'
                              ? 'Skill'
                              : 'MCP'}
                        </dd>
                        <dt>{t('targetConfigPath')}</dt>
                        <dd>
                          <code>{displayPath(host.configPath)}</code>
                        </dd>
                      </dl>
                      {host.reloadHint && <p className="hint">{noticeText(host.reloadHint)}</p>}
                    </article>
                  ))
                ) : (
                  <div
                    className={`agent-detail is-${agent.state}${selected === agent.id ? ' is-selected' : ''}`}
                    key={agent.id}
                  >
                    <div className="agent-detail-head">
                      <strong>{instanceName(agent)}</strong>
                      <AgentDetailStatus
                        label={t(stateKeys[agent.state])}
                        messages={agent.conflicts.map((item) => `${item.target}: ${item.message}`)}
                      />
                    </div>
                    <dl>
                      <dt>{t('agentVersion')}</dt>
                      <dd>
                        {agent.version ?? t('unavailable')}
                        {agent.profile && ` (${agent.profile})`}
                      </dd>
                      <dt>{t('integrationMethod')}</dt>
                      <dd>
                        {agent.method === 'plugin'
                          ? t('localPlugin')
                          : agent.method === 'skill'
                            ? 'Skill'
                            : 'MCP'}
                      </dd>
                      <dt>{t('agentConfigRoot')}</dt>
                      <dd>
                        <code>{displayPath(agent.configRoot)}</code>
                      </dd>
                      {agent.path && (
                        <>
                          <dt>{t('pluginPath')}</dt>
                          <dd>
                            <code>{displayPath(agent.path)}</code>
                          </dd>
                        </>
                      )}
                      <dt>{t('targetConfigPath')}</dt>
                      <dd>
                        <code>{displayPath(agent.configPath)}</code>
                      </dd>
                    </dl>
                    {agent.message && <p className="warn">{noticeText(agent.message)}</p>}
                    {agent.reloadHint && <p className="hint">{noticeText(agent.reloadHint)}</p>}
                  </div>
                ),
              )}
            </div>
          </details>
        </TooltipProvider>
      )}
      <AgentGuideDialog native={native} />
    </section>
  );
}
