# ossia-integrations

This crate detects supported Agent hosts and manages the files and host configuration needed to connect them to a particular Ossia home. It depends on `ossia-types` and does not open the score library or implement backend IPC.

## Adapters and templates

Register each host adapter in [`src/registry.rs`](src/registry.rs). Implement detection, inspection, installation, synchronization and removal through [`AgentAdapter`](src/agent.rs) to keep host-specific behavior outside the backend.

[`src/resources.rs`](src/resources.rs) embeds the Skill, score templates, icon and DSH resources from `resources/`. The installed Skill contains a generated CLI guide command for the selected home; MCP launches the Ossia executable with `mcp --home <home> --port <port>`. The full Agent workflow is owned by the backend's runtime guide.

## Windows discovery

An explicit CLI path is exclusive. Otherwise Ossia searches PATH first, then known launchers, then additional executable and script candidates in host directories and the roaming npm bin directory. Bare command names resolve in `.exe`, `.com`, `.cmd`, `.bat` order. WorkBuddy uses its bundled script and runtime.

Desktop discovery checks per-user and system installation directories. Reading an EXE version resource never launches the GUI. A missing version resource leaves the version unknown. Adapters retain their own product checks, including the Qoder IDE exclusion, Codex MSIX lookup and WorkBuddy configuration directory deduplication.

## Ownership and shared paths

`Integrator` keeps ownership records under the selected home's `integrations/managed.json`. Its default host integration root is `<home>/integrations/hosts`; `OSSIA_HOST_INTEGRATION_ROOT` can select an absolute alternative. Shared-root and per-home locks protect mutations. File hashes and host state determine whether a managed entry can be updated or removed. Conflicts are surfaced, and a caller must explicitly request overwrite before an existing host configuration is replaced.

Kimi Code and ZCode use product-specific configuration directories. Neither adapter reads or modifies `~/.agents/`.

## CLI setup

Run `ossia integrate detect` to identify the target by its ID, profile and configuration path. Inspect `ossia integrate install <id> --dry-run` before installing. It reports the current state and conflicts under `current`, the affected clients, future group enrollment and pending legacy cleanup. It does not publish a launcher or change integration files.

Review `requiresConfirmation` with the user before applying shared changes. A preview describes the current state. The install command checks for conflicts again. Check `problems` in its output and verify the connection from the target client after any required reload. For example, ask the Agent to list your local Ossia scores.

For other clients, `ossia integrate manual` exports the MCP launch command, arguments, environment and the path to the generated Skill. Install the entire directory containing `skillPath` to include the score templates. The command leaves client configuration to the caller.

## Agent integrations

### Codex

Ossia registers a local marketplace and uses the Codex CLI to install `ossia@ossia-local`. The plugin bundles the MCP server configuration, Skill and score templates. Ossia checks that Codex has enabled the plugin and loaded its MCP server. Start a new session or restart Codex after changes.

### DeepSeek Harness

Ossia uses the `dsh` CLI to add the local `ossia-dsh-plugin` bundle to the `desktop` profile. The bundle registers the MCP server and Skill. Its client can also insert a draft `/ossia` prompt with the score title and annotation count in the chat input. Start a new session or restart DeepSeek Harness after changes.

### OpenCode CLI / Desktop

Both clients share one MCP entry, Skill and custom `/ossia` command. Ossia looks for the configuration directory in `OPENCODE_CONFIG_DIR`, then `$XDG_CONFIG_HOME/opencode`, then `~/.config/opencode`. It edits `opencode.json` or `opencode.jsonc` in place, preserving comments and other settings. It keeps the existing MCP layout. For a new configuration, it uses `mcp.servers.ossia` when all detected clients run V2 and `mcp.ossia` otherwise.

Ossia installs `skills/ossia/SKILL.md` and `commands/ossia.md`. If you explicitly overwrite a command defined in `command/ossia.md` or inline in JSON, Ossia keeps that location. Resolve duplicate definitions before connecting. Start a new session or restart OpenCode, then try `/ossia List my scores`.

### Kimi Code CLI / Desktop

Both clients share the `kimi-code` switch. Ossia registers `mcpServers.ossia` in
`$KIMI_CODE_HOME/mcp.json` and installs the Skill and templates under
`$KIMI_CODE_HOME/skills/ossia/`. The default root is `~/.kimi-code`.
The retired Python CLI and its `~/.kimi` directory are outside this integration.

### Qoder CLI / Desktop

One switch connects Qoder CLI and Qoder Desktop. Both use `~/.qoder` by default.
The CLI also supports an absolute path in `QODER_CONFIG_DIR`. Ossia excludes Qoder IDE.

For each distinct configuration directory, Ossia adds `mcpServers.ossia` to
`settings.json` and installs `skills/ossia/SKILL.md`. Start a new session or
restart Qoder after changes.

### Antigravity CLI / Desktop

Both clients read the same files under `~/.gemini/config`. Ossia adds `mcpServers.ossia` to `mcp_config.json` and installs `skills/ossia/SKILL.md`. Restart the desktop app or start a new CLI session after changes.

### Claude Code / Desktop

One switch controls two separate installations. While the switch is on, `sync_managed` connects newly detected Claude clients.

- **Claude Code** installs the user-scoped `ossia@ossia-claude` plugin from a local marketplace. The plugin includes the MCP configuration, Skill and score templates. Reload the plugin or start a new session after changes.
- **Claude Desktop** uses only the `mcpServers.ossia` entry in `claude_desktop_config.json`. It can read the guide and work with existing scores through MCP. Creating source files and viewing exported images require host file tools. Fully quit and restart the app after changes.

### WorkBuddy

Each WorkBuddy configuration directory has its own connection and local marketplace. The management window shows one WorkBuddy button for multiple directories. Open it to toggle each directory separately. Connecting one directory leaves other directories, including future installations, unchanged. Installations sharing a directory use the newest detected app. Ossia uses the bundled `codebuddy` CLI to install `ossia@ossia-workbuddy` with the MCP configuration, Skill and score templates. Restart WorkBuddy and start a new task. Approve the Ossia MCP connector before first use.

### Pi

Pi must support built-in MCP configuration through `mcp.json`. Ossia checks `pi mcp --help` before installation and reports that an update is required if the feature is missing. It adds `mcpServers.ossia` to `mcp.json` and installs `skills/ossia/SKILL.md` under `PI_CODING_AGENT_DIR` (default `~/.pi/agent`). Run `/reload` in the current session or start a new one.

### ZCode

The `zcode` switch adds `~/.zcode/cli/ossia-plugin` to `plugins.dirs` in
`~/.zcode/cli/config.json`. This local plugin bundles the stdio MCP server and
the full Skill. It leaves the native MCP server list alone so ZCode can keep
loading user-defined services. Enable plugins in ZCode before connecting.

## Checks

```sh
cargo test -p ossia-integrations
```

`tests/native_hosts.rs` provides ignored tests for real host CLIs and temporary host directories; host session reload behavior must be checked in the host itself.
