# MCP and CLI

Use MCP when available. If its tools are unavailable or the MCP server cannot
connect, use the CLI command bound to this instance in the installed Skill.
Ossia publishes `<data-root>/ossia` on macOS and `<data-root>\ossia.exe` on
Windows at startup. Keep `--home` and any resource options from that command so
both transports address the same library.

CLI subcommands use kebab-case names derived from the MCP tool without the
`ossia_` prefix: `ossia_write_source` becomes `write-source`. Operations with
parameters accept a single JSON object with the same fields as MCP, for example
`job '{"action":"get","jobId":"…"}'`.
CLI `doctor` provides offline diagnostics. Run `guide` to get the manual's path,
byte size and line count; `--help` lists commands and options. CLI results are
JSON. Score operations start the resident backend on demand.
For an operation's JSON schema, run `ossia schema <command>` (CLI or `ossia_`
tool name); this does not start the backend. MCP and CLI expose input schemas,
not output schemas. Use the returned response and topic guides to interpret results.

An operation error does not mean MCP is unavailable. If a write loses its
response, inspect current state before retrying through another transport.
