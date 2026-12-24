import type {
  AgentIntegration,
  AgentsSnapshot,
  ManagementPreferences,
  ManagementScorePreview,
  ManagementScoreSummary,
  ManagementSnapshot,
  StorageStatus,
  UpdateSnapshot,
} from '../../src/generated/protocol.ts';

/** Construct the management window's initial state for a browser test. */
export function managementData({
  empty = false,
  initializing = false,
  agentLoadError = '',
  agentConfigError = '',
  agentConfigManaged = false,
  dshState = 'available',
  workbuddies = [],
  claude = false,
  pendingRemoval = false,
  claudeHostError = '',
  claudeUnmanaged = false,
  antigravityConflict = false,
  opencode = false,
  qoder = false,
  pi = false,
  localAgents = false,
  initialRuntime = false,
  lanAccess = false,
  scores = [],
  archivedScores = [],
  previewStates = {},
  updateState,
  releaseNotesState,
  applyResult,
  githubTokenMasked = null,
  ossiaOmrProvider = 'custom',
  ossiaOmrEnabled = false,
  ossiaOmrUrl = null,
  ossiaOmrTokenMasked = null,
  ossiaOmrCustomTokenMasked = null,
  codexConfigPath = '/Users/example/.codex/config.toml',
}: {
  pendingRemoval?: boolean;
  claude?: boolean | 'desktop' | 'code';
  claudeHostError?: string;
  claudeUnmanaged?: boolean;
  antigravityConflict?: boolean;
  opencode?: boolean | 'conflict';
  qoder?: boolean;
  pi?: boolean;
  localAgents?: boolean;
  empty?: boolean;
  initializing?: boolean;
  agentLoadError?: string;
  agentConfigError?: string;
  agentConfigManaged?: boolean;
  dshState?: AgentIntegration['state'];
  workbuddies?: Array<{
    id?: string;
    state?: AgentIntegration['state'];
    installed?: boolean;
    enabled?: boolean;
    configRoot?: string;
    path?: string;
    version?: string;
  }>;
  initialRuntime?: boolean;
  lanAccess?: boolean;
  scores?: ManagementScoreSummary[];
  archivedScores?: ManagementScoreSummary[];
  previewStates?: Record<string, ManagementScorePreview>;
  updateState?: UpdateSnapshot;
  releaseNotesState?: UpdateSnapshot;
  applyResult?: UpdateSnapshot;
  githubTokenMasked?: string | null;
  ossiaOmrProvider?: 'ossia' | 'custom';
  ossiaOmrEnabled?: boolean;
  ossiaOmrUrl?: string | null;
  ossiaOmrTokenMasked?: string | null;
  ossiaOmrCustomTokenMasked?: string | null;
  codexConfigPath?: string;
} = {}) {
  const preferences: ManagementPreferences = {
    theme: 'system',
    language: 'zh-CN',
    trayClickAction: 'window',
    startupAction: 'window',
    trayClickActionEditable: true,
    storageCacheLimit: 'gib1',
    storageAutoCleanup: true,
    lanAccess,
    allowLanScoreCopy: false,
    autoDownload: true,
    updateChannel: 'stable',
    updateChannelPreference: 'auto',
    updateSource: updateState?.source ?? 'ossia',
    githubTokenMasked,
    ossiaOmrProvider,
    audiverisEnabled: false,
    ossiaOmrEnabled,
    ossiaOmrOfficialUrl: 'https://ossia.maisow.com/omr',
    ossiaOmrUrl,
    ossiaOmrTokenMasked,
    ossiaOmrCustomTokenMasked,
    launchAtLogin: false,
    launchAtLoginEditable: true,
    appVersion: '0.1.0',
  };
  const status: ManagementSnapshot = {
    home: '/tmp/ossia',
    engineRoot: '/tmp/lilypond',
    runtime: null,
    error: null,
  };
  if (initialRuntime) {
    status.runtime = {
      runtimeVersion: '0.1.0',
      protocolVersion: 10,
      schemaVersion: 2,
      instanceId: 'test',
      home: status.home,
      webBaseUrl: preferences.lanAccess ? 'http://192.168.1.20:3212' : 'http://127.0.0.1:3212',
      capabilities: [],
    };
  }
  const connected: AgentIntegration = {
    id: 'codex',
    name: 'Codex',
    icon: 'codex',
    method: 'plugin',
    state: 'installed',
    error: null,
    installed: true,
    enabled: true,
    managed: true,
    pendingRemoval: false,
    version: '0.167.0',
    executable: '/Applications/ChatGPT.app/Contents/MacOS/codex',
    configRoot: '/Users/example/.codex',
    configPath: codexConfigPath,
    profile: null,
    path: '/project/.ossia/integrations/hosts/codex/marketplace/plugins/ossia',
    reloadHint: { kind: 'restart-session', agent: 'Codex' },
    message: null,
    conflicts: [],
    hosts: [],
  };
  const available: AgentIntegration = {
    ...connected,
    id: 'dsh',
    name: 'DeepSeek Harness',
    icon: 'dsh',
    state: dshState,
    installed: false,
    enabled: false,
    configRoot: '/Users/example/.dsh',
    configPath: '/Users/example/.dsh/profiles/desktop/package.json',
    executable: '/Applications/DeepSeek Harness.app/Contents/Resources/runtime/cli/bin/dsh',
    path: '/project/.ossia/integrations/hosts/dsh/ossia-dsh-plugin',
    profile: 'desktop',
    version: '0.2.2-rc.1',
    reloadHint: { kind: 'restart-session', agent: 'DSH' },
    conflicts:
      dshState === 'conflict'
        ? [
            {
              target: '/project/.ossia/integrations/hosts/dsh/ossia-dsh-plugin',
              kind: 'user-config',
              message: 'the managed DSH bundle link points to another location',
            },
          ]
        : [],
  };
  if (agentConfigError)
    Object.assign(available, {
      state: 'unavailable',
      error: agentConfigError,
      managed: agentConfigManaged,
      hosts: agentConfigManaged
        ? [
            {
              name: 'DeepSeek Harness',
              error: null,
              method: 'mcp',
              state: 'unavailable',
              version: null,
              configPath: available.configPath,
              reloadHint: null,
              conflicts: [],
            },
          ]
        : [],
    });
  const workbuddyAgents: AgentIntegration[] = workbuddies.map((item, index) => {
    const state = item.state ?? 'available';
    const installed = item.installed ?? (state === 'installed' || state === 'disabled');
    const configRoot =
      item.configRoot ?? `/Users/example/.workbuddy${index === 0 ? '' : `-${index + 1}`}`;
    return {
      ...connected,
      id: item.id ?? `workbuddy:${index}`,
      name: 'WorkBuddy',
      icon: 'workbuddy',
      instanceGroup: 'workbuddy',
      state,
      installed,
      enabled: item.enabled ?? state === 'installed',
      version: item.version ?? '5.11.3 (CLI 2.176.0)',
      executable:
        '/Applications/WorkBuddy.app/Contents/Resources/app.asar.unpacked/cli/bin/codebuddy',
      configRoot,
      configPath: `${configRoot}/plugins/installed_plugins.json`,
      profile: null,
      path:
        item.path ??
        `/project/.ossia/integrations/hosts/workbuddy/${index}/marketplace/plugins/ossia`,
      reloadHint: { kind: 'workbuddy-reload-and-trust' },
      message:
        state === 'broken'
          ? { kind: 'workbuddy-plugin-missing' }
          : state === 'disabled'
            ? { kind: 'workbuddy-plugin-disabled' }
            : state === 'conflict'
              ? { kind: 'workbuddy-unmanaged-config' }
              : null,
      conflicts:
        state === 'conflict'
          ? [
              {
                target: `/project/.ossia/integrations/hosts/workbuddy/${index}/marketplace`,
                kind: 'user-config',
                message: 'the WorkBuddy marketplace name belongs to another source',
              },
            ]
          : [],
    };
  });
  const claudeAgent: AgentIntegration = {
    ...connected,
    pendingRemoval,
    id: 'claude',
    name: 'Claude',
    icon: 'claude',
    state: 'broken',
    enabled: false,
    hosts: [
      {
        name: 'Claude Desktop',
        error: null,
        method: 'mcp',
        state: 'installed',
        version: '1',
        configPath: '/claude/desktop.json',
        reloadHint: { kind: 'claude-desktop-restart' },
        conflicts: [],
      },
      {
        name: 'Claude Code',
        error: null,
        method: 'plugin',
        state: 'broken',
        version: '2',
        configPath: '/claude/code.json',
        reloadHint: { kind: 'restart-session', agent: 'Claude Code' },
        conflicts: [],
      },
    ],
  };
  if (pendingRemoval) {
    claudeAgent.hosts[0]!.state = 'available';
    claudeAgent.hosts[1]!.state = 'installed';
    claudeAgent.hosts[1]!.error = 'Plugin uninstall failed';
  }
  if (claudeHostError) claudeAgent.hosts[1]!.error = claudeHostError;
  if (claudeUnmanaged) {
    claudeAgent.managed = false;
    claudeAgent.installed = false;
    claudeAgent.hosts[0]!.state = 'available';
    claudeAgent.hosts[1]!.state = 'unavailable';
  }
  if (claude === 'desktop' || claude === 'code') {
    claudeAgent.hosts = claudeAgent.hosts.filter((host) =>
      claude === 'desktop' ? host.name === 'Claude Desktop' : host.name === 'Claude Code',
    );
    claudeAgent.name = claude === 'desktop' ? 'Claude Desktop' : 'Claude Code';
  }
  const openCodePath = '/example/.config/opencode/opencode.jsonc';
  const openCodeConflicts =
    opencode === 'conflict'
      ? [
          {
            target: '/example/.config/opencode/commands/ossia.md',
            kind: 'command',
            message: 'Command was modified',
          },
        ]
      : [];
  const openCodeAgent: AgentIntegration = {
    ...connected,
    id: 'opencode',
    name: 'OpenCode',
    icon: 'opencode',
    method: 'mcp',
    state: opencode === 'conflict' ? 'conflict' : 'installed',
    configPath: openCodePath,
    configRoot: '/example/.config/opencode',
    reloadHint: null,
    conflicts: openCodeConflicts,
    hosts: ['OpenCode Desktop', 'OpenCode CLI'].map((name) => ({
      name,
      method: 'mcp',
      error: null,
      version: '2.6.3',
      state: opencode === 'conflict' ? 'conflict' : 'installed',
      configPath: openCodePath,
      reloadHint: { kind: 'restart-session', agent: name },
      conflicts: openCodeConflicts,
    })),
  };
  const agents: AgentsSnapshot = {
    agents: empty
      ? []
      : [
          connected,
          available,
          ...workbuddyAgents,
          ...(localAgents
            ? [
                {
                  ...connected,
                  id: 'kimi-code',
                  name: 'Kimi Code',
                  icon: 'kimi-code',
                  method: 'mcp' as const,
                  configRoot: '/example/.kimi-code',
                  configPath: '/example/.kimi-code/mcp.json',
                  hosts: ['Kimi Code Desktop', 'Kimi Code CLI'].map((name) => ({
                    name,
                    method: 'mcp' as const,
                    error: null,
                    state: 'installed' as const,
                    version: '2.11.0',
                    configPath: '/example/.kimi-code/mcp.json',
                    reloadHint: { kind: 'restart-session' as const, agent: 'Kimi Code' },
                    conflicts: [],
                  })),
                },
                {
                  ...available,
                  id: 'zcode',
                  name: 'ZCode',
                  icon: 'zcode',
                  managed: false,
                  profile: null,
                  version: null,
                  reloadHint: { kind: 'restart-session' as const, agent: 'ZCode' },
                  configRoot: '/example/.zcode',
                  configPath: '/example/.zcode/cli/config.json',
                },
              ]
            : []),
          ...(claude ? [claudeAgent] : []),
          ...(opencode ? [openCodeAgent] : []),
          ...(qoder
            ? [
                {
                  ...connected,
                  method: 'mcp' as const,
                  reloadHint: null,
                  id: 'qoder',
                  name: 'Qoder',
                  icon: 'qoder',
                  configRoot: '/example/.qoder',
                  configPath: '/example/.qoder/settings.json',
                  hosts: ['Qoder Desktop', 'Qoder CLI'].map((name, index) => ({
                    name,
                    method: 'mcp' as const,
                    error: null,
                    version: index === 0 ? '0.6.12' : '1.2.4',
                    state: 'installed' as const,
                    configPath: '/example/.qoder/settings.json',
                    reloadHint: { kind: 'restart-session' as const, agent: name },
                    conflicts: [],
                  })),
                },
              ]
            : []),
          ...(pi ? [{ ...connected, id: 'pi', name: 'Pi', icon: 'pi' }] : []),
          ...(antigravityConflict
            ? [
                {
                  ...connected,
                  id: 'antigravity',
                  name: 'Antigravity',
                  icon: 'antigravity',
                  state: 'conflict' as const,
                  hosts: ['Antigravity Desktop', 'Antigravity CLI'].map((name) => ({
                    name,
                    error: null,
                    method: 'mcp' as const,
                    state: 'conflict' as const,
                    version: '1',
                    configPath: '/example/mcp_config.json',
                    reloadHint: null,
                    conflicts: [
                      { target: '/example/SKILL.md', kind: 'file', message: 'Skill was modified' },
                      {
                        target: '/example/mcp_config.json',
                        kind: 'json-entry',
                        message: 'MCP was modified',
                      },
                    ],
                  })),
                },
              ]
            : []),
        ],
    connectionOrder: empty ? [] : ['codex'],
    syncing: false,
    error: null,
  };
  const storage: StorageStatus = {
    home: '/tmp/ossia',
    totalBytes: 1_500_000_000,
    coreBytes: 1_400_000_000,
    cacheBytes: 100_000_000,
    cacheLimitBytes: 1_073_741_824,
    databaseBytes: 10_000_000,
    documentsBytes: 2_000_000,
    contentsBytes: 3_000_000,
    artifactsBytes: 100_000_000,
    transientBytes: 0,
    integrationsBytes: 1_000_000,
    documentationBytes: 0,
    soundsBytes: 0,
    jobCount: 42,
    renderCount: 18,
    coreWarning: false,
    idle: true,
  };
  const update: UpdateSnapshot = updateState ?? {
    state: 'idle',
    isDebugBuild: false,
    current: 'v0.1.0',
    source: 'ossia',
    channel: 'stable',
    latest: null,
    error: null,
    done: null,
    total: null,
    notes: null,
    staged: false,
  };
  return {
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
  };
}
