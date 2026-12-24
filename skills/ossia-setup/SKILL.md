---
name: ossia-setup
description: Install Ossia on macOS or Windows, connect the current AI agent, or verify and repair an existing connection.
---

# Set up Ossia

Set up Ossia for the current client and profile on the user's computer.
If you lack local access, link to [manual setup](https://ossia.apporz.com/#download).
Ask before changing another client, replacing settings, upgrading Ossia or
restarting the agent. Leave OS and client trust prompts to the user.

## Reuse an existing installation

Find Ossia through the current MCP command, PATH or these locations.
Preserve the instance's `--home`, `--port` and resource options. The default
home is `~/.ossia` unless overridden by `OSSIA_HOME` or `--home`.

- macOS: `Ossia.app/Contents/MacOS/ossia` under `/Applications` or
  `~/Applications`, or `<home>/ossia`.
- Windows: `ossia.exe` in the registered Ossia installation directory,
  `%LOCALAPPDATA%\Ossia`, `%ProgramFiles%\Ossia` or `<home>`.

If found, run `ossia --version`. Reuse the app and go straight to connection
checks. When online, use the sources below to mention any newer stable
version. If launch is blocked, see the OS warnings below.

## Install only if missing

Choose the native CPU architecture, including when running under Rosetta.
Stop on unsupported platforms.

| Platform                | Target        | Asset                   |
| ----------------------- | ------------- | ----------------------- |
| macOS 15+ Apple Silicon | darwin-arm64  | ossia-darwin-arm64.dmg  |
| macOS 12+ Intel         | darwin-amd64  | ossia-darwin-amd64.dmg  |
| Windows 10/11 x64       | windows-amd64 | ossia-windows-amd64.exe |

Probe both links in parallel over HTTPS. Use the first redirect from each
source to identify its versioned installer URL. Choose the newest stable
version, preferring the faster source on ties. On network failure, try the
other source for the same version.

- GitHub: `https://github.com/micooz/ossia/releases/latest/download/<asset>`
- Ossia: `https://ossia-releases.maisow.com/<target>/latest/<asset>`

Fetch `SHA256SUMS` beside the installer on the chosen source. Replace only
the filename in its versioned URL, before any further CDN redirects.
Verify the download size against `Content-Length` and SHA-256 against the
single entry for the exact filename before mounting or running it. Stop
on missing or conflicting checksums or any mismatch.

- macOS: mount the DMG read-only, copy `Ossia.app` to `/Applications` or
  `~/Applications` without overwriting an existing path, then eject the image.
- Windows: run the NSIS installer with `/S`, wait for exit code zero and
  locate the installed executable.

Confirm `ossia --version` matches the pinned release.

## Connect the current agent

Check `ossia doctor` for `engine.ok` and `ossia status` for `runtime.webBaseUrl`.
Run `ossia integrate detect` and match `agents[].id`, profile, config path and
`hosts` to the current client. WorkBuddy IDs are per installation. Ask if
ambiguous. If already configured, verify first and skip installation if
working or awaiting reload. For missing CLI features, offer an upgrade or
Ossia's manual connection guide.

**Native client**

1. Confirm `ossia integrate install --help` lists `--dry-run`. Preview with
   `ossia integrate install <id> --dry-run`. Never install without a preview.
2. Review `current` for errors and conflicts, `affectedHosts`, `legacyCleanup`
   and `includesFutureHosts`. If `requiresConfirmation` is true or scope is
   uncertain, explain the effects and ask first. Preview again if state
   changed. Never bypass a conflict or refusal through another method.
3. Run `ossia integrate install <id>`. Check `problems` even on a zero exit
   code, then inspect that client's state in `ossia integrate status`.

**Client without a native adapter**

For shell-only access, use `ossia guide` and `ossia status` and report CLI
access only. Otherwise, run `ossia integrate manual` to generate resources.
Register each supported capability in the client, reusing matching entries
and preserving unrelated settings.

- MCP: register a local stdio server named `ossia` with the returned
  `command`, `args` array and optional `env`.
- Skill: install the whole directory containing `skillPath`, including
  `references/`. The runtime Skill is `ossia`, separate from this setup guide.

## Verify from the client

For MCP, call `ossia_guide`, read its text and call `ossia_status` from the client.
Check that the client discovers any installed Skill and its references.
For Skill-only clients, run the Skill's generated guide command.

Report the version, client, method and verified capabilities in the user's
language. If a reload or approval is pending, follow `reloadHint` and give
the user the remaining checks for the next session. CLI success alone
cannot confirm MCP access. Do not create or edit scores to test setup.

## If the OS blocks installation or launch

Identify the exact warning. Ossia lacks a developer signature and macOS
notarization. Report the source and verification results. A matching checksum
alone cannot establish publisher identity or rule out malware.

**Stop** for suspected tampering, malware, a “will damage your computer”
warning or a policy block. Never disable protection or add exclusions.
For a verified official download, leave these decisions to the user.

- **macOS** — For developer or notarization warnings, the user can open
  Ossia in Finder, then check **System Settings → Privacy & Security** for
  **Open Anyway**. See [Apple's guidance](https://support.apple.com/en-us/102445).
- **Windows** — For an unrecognized app in [SmartScreen](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation),
  the user can review **More info → Run anyway**. Stop if unavailable or if
  [Smart App Control](https://support.microsoft.com/en-gb/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions) blocks the app.

If macOS says **“Ossia is damaged”** and offers no **Open Anyway**, recheck
the DMG's size and SHA-256. Only for a fresh copy from that verified
DMG, check `xattr -r /Applications/Ossia.app` for `com.apple.quarantine`.
Use the actual bundle path throughout. Stop if the check fails, the attribute
is absent, the bundle is a symlink or links lead outside it.

If the user trusts this copy, explain that clearing quarantine recursively
bypasses the normal Gatekeeper check and cannot repair corruption. Show
this optional command for the user to run themselves. Never execute it
on their behalf, use `sudo` or target a parent directory.

```sh
xattr -dr com.apple.quarantine /Applications/Ossia.app
```

After approval, resume at the blocked step without repeating a completed
installation. If the user declines or the warning persists, stop and report it.
