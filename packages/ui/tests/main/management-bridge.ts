import type {
  AgentsChange,
  AgentsSnapshot,
  ManagementPreferences,
  ManagementPreferencesChange,
  ManagementScorePreview,
  ManagementScoreSummary,
  ManagementSnapshot,
  OssiaOmrSettingsChange,
  StorageCleanupReport,
  StorageStatus,
  UpdateSnapshot,
} from '../../src/generated/protocol.ts';
import type { createModelBridge } from './management-models.ts';

/** Install the Tauri mock in the browser before the management page loads. */
export function installManagementBridge(raw: string, createModels: typeof createModelBridge) {
  const {
    preferences,
    status,
    agents,
    storage,
    initializing,
    agentLoadError,
    scores,
    archivedScores,
    previewStates,
    update,
    releaseNotesState,
    applyResult,
  } = JSON.parse(raw) as {
    preferences: ManagementPreferences;
    status: ManagementSnapshot;
    agents: AgentsSnapshot;
    storage: StorageStatus;
    initializing: boolean;
    agentLoadError: string;
    scores: ManagementScoreSummary[];
    archivedScores: ManagementScoreSummary[];
    previewStates: Record<string, ManagementScorePreview>;
    update: UpdateSnapshot;
    releaseNotesState?: UpdateSnapshot;
    applyResult?: UpdateSnapshot;
  };
  const models = createModels(preferences);
  let websiteScore: string | null = null;
  let callbackId = 0;
  const callbacks = new Map<number, (event: unknown) => void>();
  const eventHandlers = new Map<string, number>();
  let releaseAgentChange: (() => void) | null = null;
  let agentStateError = agentLoadError;
  let holdAgentState = false;
  let releaseAgentState: (() => void) | null = null;
  const commands: string[] = [];
  const confirmedVersions: (string | undefined)[] = [];
  const agentChanges: AgentsChange[] = [];
  const forgottenAgents: string[] = [];
  const previewCalls: string[] = [];
  const openedScores: string[] = [];
  const openedLinks: string[] = [];
  const readyPreview: ManagementScorePreview = {
    state: 'ready',
    dataUrl:
      'data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIxIiBoZWlnaHQ9IjEiPjwvc3ZnPg==',
  };
  const outcomes = new Map<string, ManagementScorePreview>();
  for (const score of scores) {
    outcomes.set(score.documentId, previewStates[score.documentId] ?? readyPreview);
  }
  for (const score of archivedScores) {
    outcomes.set(score.documentId, previewStates[score.documentId] ?? readyPreview);
  }
  const internals = {
    transformCallback: (callback: (event: unknown) => void) => {
      const id = ++callbackId;
      callbacks.set(id, callback);
      return id;
    },
    invoke: async (
      command: string,
      args?: {
        enabled?: boolean;
        model?: string;
        language?: string;
        confirmedVersion?: string;
        token?: string | null;
        event?: string;
        handler?: number;
        agentId?: string;
        change?: AgentsChange | ManagementPreferencesChange | OssiaOmrSettingsChange;
        args?: {
          limit?: number;
          offset?: number;
          documentId?: string;
          title?: string;
          retry?: boolean;
        };
      },
    ) => {
      commands.push(command);
      if (command === 'management_drop_score') {
        if (!(args instanceof Uint8Array) || args[0] !== 31 || args[1] !== 139)
          throw new Error('Expected a binary package');
        ownWindow.emitWebsiteScore?.(scores[0]!.documentId);
        return;
      }
      if (command === 'management_take_website_score') {
        const id = websiteScore;
        websiteScore = null;
        return id;
      }
      if (command === 'management_preferences') return preferences;
      if (command === 'update_state' || command === 'update_check') return update;
      if (command === 'release_notes') return releaseNotesState ?? update;
      if (command === 'update_apply') {
        confirmedVersions.push(args?.confirmedVersion);
        return applyResult ?? update;
      }
      if (command === 'update_cancel') {
        Object.assign(update, { state: 'idle', latest: null, done: null, total: null });
        return { ...update };
      }
      if (command === 'update_token_set') {
        preferences.githubTokenMasked = args?.token ? '••••••••test' : null;
        return { ...preferences };
      }
      if (command === 'open_external_url') {
        openedLinks.push((args as { url?: string } | undefined)?.url ?? '');
        return null;
      }
      if (command === 'management_preferences_change' && args?.change) {
        const change = args.change as ManagementPreferencesChange;
        Object.assign(preferences, args.change);
        if (change.updateChannel !== undefined) {
          preferences.updateChannel = change.updateChannel === 'beta' ? 'beta' : 'stable';
          preferences.updateChannelPreference = change.updateChannel;
        }
        if (status.runtime) {
          status.runtime.webBaseUrl = preferences.lanAccess
            ? 'http://192.168.1.20:3212'
            : 'http://127.0.0.1:3212';
        }
        return { ...preferences };
      }
      if (
        command === 'management_ossia_omr_settings_set' &&
        args?.change &&
        'clearToken' in args.change
      ) {
        preferences.ossiaOmrProvider = args.change.provider;
        if (args.change.enabled != null) preferences.ossiaOmrEnabled = args.change.enabled;
        if (args.change.clearToken) {
          if (args.change.provider === 'ossia') preferences.ossiaOmrTokenMasked = null;
          else preferences.ossiaOmrCustomTokenMasked = null;
        } else if (args.change.token) {
          const masked = `••••••••${args.change.token.slice(-4)}`;
          if (args.change.provider === 'ossia') preferences.ossiaOmrTokenMasked = masked;
          else preferences.ossiaOmrCustomTokenMasked = masked;
        }
        if (args.change.clearUrl) {
          preferences.ossiaOmrUrl = null;
        } else if (args.change.url !== null && args.change.url !== undefined) {
          preferences.ossiaOmrUrl = args.change.url;
        }
        return { ...preferences };
      }
      const modelResult = await models.invoke(command, args);
      if (modelResult !== undefined) return modelResult;
      if (command === 'management_status') return structuredClone(status);
      if (command === 'management_storage_status') return status.runtime ? storage : null;
      if (command === 'management_storage_cleanup') {
        const report: StorageCleanupReport = {
          freedBytes: 2_500_000,
          removedJobs: 2,
          removedRenders: 1,
          removedContentObjects: 0,
          removedCacheFiles: 3,
          removedStagingDirs: 0,
          overLimit: false,
          warnings: [],
        };
        storage.cacheBytes = Math.max(0, storage.cacheBytes - report.freedBytes);
        storage.totalBytes = Math.max(0, storage.totalBytes - report.freedBytes);
        storage.artifactsBytes = storage.cacheBytes;
        storage.jobCount = Math.max(0, storage.jobCount - report.removedJobs);
        storage.renderCount = Math.max(0, storage.renderCount - report.removedRenders);
        return report;
      }
      if (command === 'management_agent_manual_integration') {
        if (ownWindow.failManualGuide) {
          ownWindow.failManualGuide = false;
          throw new Error('unavailable');
        }
        return {
          command: '/Applications/Ossia App/ossia',
          args: [
            'mcp',
            '--home',
            '/data with spaces',
            '--port',
            '4321',
            '--engine-root',
            '/engine with spaces',
          ],
          env: {},
          skillPath: '/data with spaces/integrations/manual/skills/ossia/SKILL.md',
        };
      }
      if (command === 'management_agents_state') {
        if (agentStateError) throw new Error(agentStateError);
        if (initializing) {
          await new Promise<void>((resolve) => {
            ownWindow.finishAgentDetection = resolve;
          });
        }
        const snapshot = structuredClone(agents);
        if (holdAgentState) {
          holdAgentState = false;
          await new Promise<void>((resolve) => {
            releaseAgentState = resolve;
          });
        }
        return snapshot;
      }
      if (command === 'management_agents_forget') {
        const id = String(args?.agentId);
        forgottenAgents.push(id);
        const agent = agents.agents.find((item) => item.id === id);
        if (agent) agent.managed = false;
        agents.connectionOrder = agents.connectionOrder.filter((item) => item !== id);
        return structuredClone(agents);
      }
      if (command === 'management_agents_change' && args?.change && 'agentIds' in args.change) {
        agentChanges.push(args.change as AgentsChange);
        await new Promise<void>((resolve) => {
          releaseAgentChange = resolve;
        });
        for (const agent of agents.agents) {
          if (!args.change.agentIds.includes(agent.id)) continue;
          agent.pendingRemoval = false;
          delete agent.syncError;
          agent.installed = args.change.enabled;
          agent.enabled = args.change.enabled;
          agent.managed = args.change.enabled;
          agent.state = args.change.enabled ? 'installed' : 'available';
          for (const host of agent.hosts) {
            host.state = agent.state;
            host.error = null;
          }
          agents.connectionOrder = agents.connectionOrder.filter((id) => id !== agent.id);
          if (args.change.enabled) agents.connectionOrder.push(agent.id);
        }
        return { snapshot: agents, problems: [] };
      }
      if (command === 'management_open_data_directory') return null;
      if (command === 'management_open_log_directory') return null;
      if (command === 'management_export_diagnostics') return true;
      if (command === 'management_open_service') {
        if (!status.runtime) throw new Error('local service is not running');
        openedLinks.push(status.runtime.webBaseUrl);
        return null;
      }
      if (command === 'management_start') {
        status.runtime = {
          runtimeVersion: '0.1.0',
          protocolVersion: 10,
          schemaVersion: 2,
          instanceId: 'test',
          home: status.home,
          webBaseUrl: preferences.lanAccess ? 'http://192.168.1.20:3212' : 'http://127.0.0.1:3212',
          capabilities: [],
        };
        return status;
      }
      if (command === 'management_stop') {
        status.runtime = null;
        return null;
      }
      if (command === 'management_scores' || command === 'management_archived_scores') {
        const source = command === 'management_scores' ? scores : archivedScores;
        const offset = args?.args?.offset ?? 0;
        const limit = args?.args?.limit ?? 50;
        const items = source.slice(offset, offset + limit);
        const end = offset + items.length;
        return {
          items,
          total: source.length,
          offset,
          nextOffset: end < source.length ? end : null,
        };
      }
      if (command === 'management_score_preview') {
        const documentId = args?.args?.documentId;
        if (!documentId) throw new Error('score preview requires documentId');
        previewCalls.push(documentId);
        return outcomes.get(documentId) ?? { state: 'missing' };
      }
      if (command === 'management_rename_score') {
        const score = scores.find((item) => item.documentId === args?.args?.documentId);
        const title = args?.args?.title;
        if (!score || !title || Array.from(title).length > 200) throw new Error('Invalid title');
        score.title = title;
        score.updatedAt = new Date().toISOString();
        return score;
      }
      if (command === 'management_archive_score') {
        const documentId = args?.args?.documentId;
        const index = scores.findIndex((score) => score.documentId === documentId);
        if (index < 0) throw { code: 'not-found', message: 'score not found' };
        const score = scores[index];
        if (!score) throw { code: 'not-found', message: 'score not found' };
        scores.splice(index, 1);
        const archivedAt = new Date().toISOString();
        archivedScores.unshift({ ...score, archivedAt });
        return { ...score, deletedAt: archivedAt };
      }
      if (command === 'management_restore_score') {
        const documentId = args?.args?.documentId;
        const index = archivedScores.findIndex((score) => score.documentId === documentId);
        if (index < 0) throw { code: 'not-found', message: 'archived score not found' };
        const score = archivedScores[index];
        if (!score) throw { code: 'not-found', message: 'archived score not found' };
        archivedScores.splice(index, 1);
        scores.unshift({ ...score, archivedAt: null });
        return {
          documentId: score.documentId,
          url: `http://127.0.0.1:3212/scores?documentId=${score.documentId}`,
          title: score.title,
          headVersionId: null,
          sourceHash: '0'.repeat(64),
          dirty: false,
          editState: 'idle',
        };
      }
      if (command === 'management_delete_score') {
        const documentId = args?.args?.documentId;
        const index = archivedScores.findIndex((score) => score.documentId === documentId);
        if (index < 0) throw { code: 'not-found', message: 'archived score not found' };
        archivedScores.splice(index, 1);
        outcomes.delete(documentId ?? '');
        return { documentId };
      }
      if (command === 'management_open_score') {
        const documentId = args?.args?.documentId;
        if (!documentId) throw new Error('open score requires documentId');
        if (!scores.some((score) => score.documentId === documentId)) {
          throw { code: 'not-found', message: 'active score not found' };
        }
        openedScores.push(documentId);
        return null;
      }
      if (command === 'plugin:event|listen') {
        if (args?.event && args.handler) eventHandlers.set(args.event, args.handler);
        return 1;
      }
      if (command === 'plugin:event|unlisten') return null;
      throw new Error(`unexpected Tauri command: ${command}`);
    },
  };
  const ownWindow = window as Window & {
    failManualGuide?: boolean;
    __TAURI_INTERNALS__?: typeof internals;
    managementCommands?: string[];
    confirmedVersions?: (string | undefined)[];
    emitUpdate?: (next: UpdateSnapshot) => void;
    managementAgentChanges?: AgentsChange[];
    managementForgottenAgents?: string[];
    scorePreviewCalls?: string[];
    openedScores?: string[];
    openedLinks?: string[];
    emitLanguage?: (language: string) => void;
    emitRuntimeStarted?: () => Promise<void>;
    emitWebsiteScore?: (id: string) => void;
    setWebBaseUrl?: (url: string) => void;
    setScores?: (scores: ManagementScoreSummary[]) => void;
    setScorePreview?: (documentId: string, outcome: ManagementScorePreview) => void;
    finishAgentDetection?: () => void;
    setAgentState?: (id: string, enabled: boolean) => void;
    setAgentStateError?: (message: string) => void;
    holdAgentState?: () => void;
    releaseAgentState?: () => void;
    releaseAgentChange?: () => boolean;
    holdMuscriptorStatus?: () => void;
    muscriptorStatusHeld?: () => boolean;
    releaseMuscriptorStatus?: () => boolean;
    __TAURI_EVENT_PLUGIN_INTERNALS__?: {
      unregisterListener: () => void;
    };
  };
  ownWindow.emitUpdate = (next) => {
    Object.assign(update, next);
    const handler = eventHandlers.get('ossia://update');
    if (handler) callbacks.get(handler)?.({ event: 'ossia://update', id: 1, payload: next });
  };
  ownWindow.emitLanguage = (language) => {
    preferences.language = language as ManagementPreferences['language'];
    const handler = eventHandlers.get('ui-language-changed');
    if (handler)
      callbacks.get(handler)?.({ event: 'ui-language-changed', id: 1, payload: language });
  };
  ownWindow.emitWebsiteScore = (id) => {
    websiteScore = id;
    const handler = eventHandlers.get('website-score-ready');
    if (handler) callbacks.get(handler)?.({ event: 'website-score-ready', id: 1, payload: null });
  };
  ownWindow.emitRuntimeStarted = async () => {
    const snapshot = await internals.invoke('management_start');
    const handler = eventHandlers.get('runtime-started');
    if (handler) callbacks.get(handler)?.({ event: 'runtime-started', id: 1, payload: snapshot });
  };
  ownWindow.setWebBaseUrl = (url) => {
    if (status.runtime) status.runtime.webBaseUrl = url;
  };
  ownWindow.managementCommands = commands;
  ownWindow.confirmedVersions = confirmedVersions;
  ownWindow.managementAgentChanges = agentChanges;
  ownWindow.managementForgottenAgents = forgottenAgents;
  ownWindow.setAgentState = (id, enabled) => {
    const agent = agents.agents.find((item) => item.id === id);
    if (!agent) return;
    agent.installed = enabled;
    agent.enabled = enabled;
    agent.managed = enabled;
    agent.state = enabled ? 'installed' : 'available';
  };
  ownWindow.setAgentStateError = (message) => {
    agentStateError = message;
  };
  ownWindow.holdAgentState = () => {
    holdAgentState = true;
  };
  ownWindow.holdMuscriptorStatus = models.holdStatus;
  ownWindow.muscriptorStatusHeld = models.statusHeld;
  ownWindow.releaseMuscriptorStatus = models.releaseStatus;
  ownWindow.releaseAgentState = () => {
    releaseAgentState?.();
  };
  ownWindow.scorePreviewCalls = previewCalls;
  ownWindow.openedScores = openedScores;
  ownWindow.openedLinks = openedLinks;
  ownWindow.setScores = (next) => {
    scores.splice(0, scores.length, ...next);
    for (const score of next) {
      if (!outcomes.has(score.documentId)) outcomes.set(score.documentId, readyPreview);
    }
  };
  ownWindow.setScorePreview = (documentId, outcome) => outcomes.set(documentId, outcome);
  ownWindow.releaseAgentChange = () => {
    const release = releaseAgentChange;
    releaseAgentChange = null;
    release?.();
    return Boolean(release);
  };
  ownWindow.__TAURI_INTERNALS__ = internals;
  ownWindow.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: () => {},
  };
}
