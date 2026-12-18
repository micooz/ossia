# Self-update

The desktop management process checks the selected source, downloads the asset
for the current platform, verifies it, and replaces the application. The default
source is GitHub Releases for `micooz/ossia`; the built-in Ossia feed is also
selectable. The selected download source also applies to
[model service files](self-hosted-mirrors.md#model-service-dependencies).
The score page and local backend do not contact either source.

## Access

Ossia checks and downloads work anonymously. A fine-grained GitHub token with
read-only **Contents** access to `micooz/ossia` is optional and is used only
when the GitHub source is selected. The token is stored in
`<data-directory>/preferences.json` and is never returned to the UI. The
management window shows only a masked suffix.

The desktop client uses HTTP and HTTPS proxy environment variables and the
native proxy settings on macOS and Windows. SOCKS proxies are supported.
GitHub can rate-limit anonymous checks on a shared connection. Wait for the
indicated retry time, set a token, or choose the Ossia source in About.
If GitHub rejects a configured token, replace or remove it before retrying.

When configured, the token is sent only to `https://api.github.com`. GitHub
release assets are requested through the asset API; the signed redirect is
followed without the token. The Ossia source never sends an authorization
header. Only HTTPS is accepted outside loopback test servers.

The feed contract and a self-hosted mirror guide are in
[`self-hosted-mirrors.md`](self-hosted-mirrors.md).

## Channels and build eligibility

- `stable` accepts only non-prerelease releases.
- `beta` accepts beta releases and stable releases.

Stable is the default. A beta build defaults to beta. Debug builds can manually
check and download the latest release in the selected channel, even when its
version is equal to or older than the build version. Downloads use the normal
asset selection and checksum verification; debug builds cannot install them.

Distributable packages set the build stamp from their package version; an
explicit `OSSIA_BUILD_STAMP` must match it. Development builds that bypass the
package script fall back to an exact Git tag or `git describe`. Only non-debug
builds with an exact release tag can replace themselves. Other non-debug builds
report `source`.

## Lifecycle

The GUI performs one launch check five seconds after startup. While the
management process remains running, it checks every 24 hours on the stable
channel and every 6 hours on the beta channel. Manual checks are always
available. Changing the source, channel or automatic-download preference takes
effect on the next check; it does not start one immediately. Debug builds skip
scheduled checks; a manual check downloads when automatic download is enabled.
Other source builds stop the scheduler after reporting `source`.

Automatic download is enabled by default. A found release downloads silently
and waits for the user. **Update** in the title bar or on the About page opens
the release notes. Opening the notes directly from About offers the same
**Update** button when an update is available. **Close** and Escape dismiss the
dialog and keep any verified download until Ossia exits.

Only **Update** in the dialog confirms installation. Ossia rechecks the feed,
downloads and verifies the package if needed, then installs and restarts.
If the target version changes, Ossia shows the new release notes and waits
for another confirmation.
With automatic downloads off, checks still announce a newer release even
when an older package has already been verified. Only a package matching the
current target is marked ready. An empty feed clears the staged package.

In debug builds, **Update** in the release notes displays a notice and leaves
the dialog open. It does not check, download or install anything. **Download
and verify** in the title bar and on the About page still tests the package.

Downloads can be cancelled from the About page or title bar. Cancellation
stops active requests and allows changing the source. Ossia keeps partial
ranges in `<data-directory>/downloads/` across restarts. A later download
with the same expected size and SHA-256 can resume from those offsets.
Ossia removes the ranges after verification, including on a checksum mismatch.
To discard unfinished downloads, quit Ossia and remove this cache directory.

Only one check, download, or install may run at a time. A verified download
survives a failed later check, but not a process restart. A scheduled check that
finds another operation in progress retries after one hour. Failed checks retry
after 1, 2, 4, 8, 16, then 24 hours; a successful check resets the delay.

The last completed check is shared with Agent status in
`<data-directory>/update/status.json`. It includes the checked version, source,
channel and Unix check time, but no credentials or release notes. MCP
`ossia_status` and CLI `status` mark results older than the channel's check
interval as stale. Changing the source or channel invalidates the result; on
desktop startup, a different running build also invalidates it.

## Verification and installation

The updater matches the complete release asset name for the current target:

| Platform       | Asset                     |
| -------------- | ------------------------- |
| macOS arm64    | `ossia-darwin-arm64.zip`  |
| macOS Intel    | `ossia-darwin-amd64.zip`  |
| Windows x86_64 | `ossia-windows-amd64.exe` |

DMGs are not selected. GitHub's asset `digest` is
used when present; otherwise the updater reads `SHA256SUMS`. No digest and no
matching checksum entry is an error.

- macOS: `ditto` extracts the ZIP into `.ossia-update` beside the `.app`, then
  swaps the bundle and restores the old bundle if the new one cannot be moved
  into place.
- Windows: Ossia hands the verified installer off to NSIS in passive mode
  (`/P /UPDATE /R`) and exits. NSIS displays progress and any errors closing
  processes that hold the executable open. On success it restarts Ossia with
  the original arguments passed through `/ARGS`.

Before an install, Ossia stops the local backend and cancels running tasks;
uncommitted source files are preserved. The updater waits for the library lock
to be released before installing. If an existing backend owns an older model
layout at desktop startup, Ossia waits for its active jobs and requests a stop
before migrating the model files. If installation or handoff fails while the
desktop is still running, it attempts to restore a previously running backend.

On macOS a separate process group waits for the old app to exit and starts the
new executable with the original arguments. If Ossia cannot schedule the
restart after replacing the bundle, About asks the user to quit and reopen
Ossia. Further checks and installations stop until then. The relaunch log is
`<data-directory>/logs/relaunch.log`. Before a relaunch, the file is cleared
if it has reached 5 MiB; output from that relaunch may exceed the threshold.
It contains process output and does not have the structured log's field filtering.

## Release notes

The cache is `<data-directory>/update/releases.json`. Startup loads cached notes
only for the selected source and channel. Ossia selects the range from the installed version
to the target, capped at five releases. Source and debug builds show the newest
five visible releases. On-demand note checks in debug builds include prereleases
even when the saved channel is stable. Opening the dialog loads missing notes
from the selected source. If no notes are available, an installable version
still shows its version number, a localized notice and the confirmation button.

Release bodies use `<!-- lang:zh -->` to separate English and Chinese and stop at
`### Installation` or `### 安装说明`. Releases marked
`<!-- ossia:internal-only -->` are retained for range selection but excluded from
the dialog; an entirely maintenance-only range shows one localized notice.

The dialog renders a restricted Markdown subset. Images are reduced to alt text,
non-HTTPS links are removed, and HTTPS links open through the system browser.

## Tauri surface

Only the `management` window has these commands:

- `update_state`
- `update_check`
- `update_cancel`
- `release_notes`
- `update_apply` takes the `confirmedVersion` shown in the dialog. The installer
  also checks the staged package version against this value.
- `update_token_set`
- `open_external_url`

Snapshots are emitted on `ossia://update`. The states are `idle`, `checking`,
`auth_required`, `latest`, `source`, `no_release`, `found`, `downloading`,
`ready`, `installing`, `restart_required`, and `error`.

## Limits

Ossia ships without an embedded release credential. macOS and
Windows packages are unsigned; Gatekeeper or SmartScreen may still warn.
