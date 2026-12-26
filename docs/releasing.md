# Releasing Ossia

## GitHub setup

The release workflows expect `micooz/ossia` with `main` as the release branch.
Configure the mirror repository secrets `OSSIA_RELEASES_URL`,
`OSSIA_RELEASES_BUCKET`, `OSSIA_RELEASES_REGION`, `OSSIA_RELEASES_SECRET_ID` and
`OSSIA_RELEASES_SECRET_KEY`. The prefix, temporary token and access settings
`OSSIA_RELEASES_PREFIX`, `OSSIA_RELEASES_SECURITY_TOKEN` and `OSSIA_RELEASES_ACL`
are optional.

The [Check workflow](../.github/workflows/check.yml) runs on pull requests
and pushes to `main`. Avoid `[skip ci]` on a release commit. The release
requires the latest `Check` run triggered by a push to `main` for that exact
commit to pass. A pull request check alone cannot satisfy this requirement.

The [Warm release cache workflow](../.github/workflows/cache-release.yml)
runs independently on `main` when a Cargo lockfile or the workflow changes.
Run it manually on `main` to refresh missing caches. Releases can proceed
without waiting for it and build dependencies on a cache miss.

## Mac mini packaging

Set OSSIA_MINI_RELEASE_MODE to `prefer` on the public repository and
enable ALLOW_SOURCE and ALLOW_RELEASE in the private controller repository.
Set OSSIA_MINI_RELEASE_MODE to `off` to use only hosted release builds.
These settings are independent of OSSIA_MINI_MODE for Check.

The tag workflow waits for Check and offline documentation before it
requests a [packaging run](../.github/workflows/mini-release.yml) on
protected main. Only main can use the mini-controller environment and
its App key. Keep MINI_REVISION pinned to the reviewed private main
commit. The worker accepts only the checked public main tip. The tag
supplies the version. If main has advanced, use hosted builders.

The dedicated account needs the Xcode command line tools, Python 3.9 or
later, Node 24.22.2, pnpm 12.4.1, Rust 1.92.0 and Rosetta for Intel.
Keep the Node version used to generate release documentation in sync with
the worker so the bundled SQLite versions match. The worker writes the
DMG layout directly without requiring Finder automation permission.

The mini packages ARM64 and Intel serially, running the installed app,
DMG and ZIP checks for each. It uploads candidate files to the private
run. The controller checks the artifact digest and transfers the unopened
archive. The tag workflow checks the release run and attempt, tag object,
commit, documentation hash, engine IDs, filenames and checksums before
accepting each pair. A busy or unavailable worker, failed dispatch, timeout
or missing archive selects hosted macOS. An incomplete or invalid pair
selects the hosted builder for that architecture. Windows runs independently.
Only the tag workflow can publish. A manual packaging dispatch builds
candidates without creating tags, releases or update manifests.

## Tag format

Use annotated tags in one of these forms:

```text
v0.1.0
v0.1.0-beta.1
```

Stable tags become the Latest release. Beta tags become Pre-releases and never
become Latest. Keep the same version if a release fails before publication.
Never move a tag after its release or pre-release is public.

Before retrying, confirm that the release is absent or still a draft,
the tag is still the highest release tag and the previous run has stopped.
For a transient failure, rerun the failed jobs on the same commit. If a fix
changes the notes, obtain [fresh approval](#draft-and-approve) before pushing
the fix to `main`. Wait for the full `Check` on the new commit. For a
message-only correction, get developer approval and keep the checked
commit. Recreate the annotated tag, verify its output against the approved
preview and push with an explicit lease against the previously verified
remote tag object ID. This starts a new `Release` run.

## Release flow

1. Choose a version above all existing release tags and prepare the
   [tag message](#tag-message) for the target commit. Preview the file
   locally before creating any tag.

   ```sh
   node scripts/release/notes.mjs v0.1.0 --message-file /path/to/message.md
   ```

   **Obtain [developer approval](#draft-and-approve) before pushing to
   `main` to trigger `Check`.** If the commit is already on `main`, request
   approval immediately, even if `Check` is still running.

2. Push the approved changes to `main` if needed. Wait for the full `Check`
   workflow on the target commit to pass before creating the annotated tag.
   Use the approved message file and the checked commit SHA.

   ```sh
   git tag -a v0.1.0 --cleanup=whitespace -F /path/to/message.md <commit>
   node scripts/release/notes.mjs v0.1.0
   ```

   Compare the output with the approved preview. If it differs, stop and
   resolve the discrepancy. Push the matching tag to start the release.

   ```sh
   git push origin refs/tags/v0.1.0
   ```

3. [Release](../.github/workflows/release.yml) verifies the highest release
   tag and its commit on `main`, validates the annotation and uploads the
   assembled `release-notes.md` artifact before cancelling older runs.
4. The workflow waits up to 45 minutes for `Check` in parallel with offline
   documentation generation. Once the documentation is ready, each platform
   packages it and verifies the installed payload.
5. After `Check` and all builds succeed, `Release` calls
   [Publish mirror](../.github/workflows/publish-mirror.yml) with `sounds_tag`
   to stage and verify sound packs. Installer manifests stay unchanged.
6. The publish job checks the availability and size of model dependencies
   on the Ossia mirror, collects the release assets and replaces any draft
   for this tag. It verifies the draft's asset list, publishes the release
   and checks both public sound sources.
7. After `Release` succeeds, `Publish mirror` downloads the published assets
   and verifies all five installers against `SHA256SUMS` before uploading any
   target. Each `<target>/<version>/` directory contains the installers and
   the original `SHA256SUMS`.
8. Compare the published GitHub body and all three update manifests with
   the approved preview. [Synchronize revisions](#synchronize-approved-revisions)
   only if the published notes need changes.

Packaging requires a clean Git working tree. The workflow passes
`--release-tag` to `pnpm package`. The script temporarily updates the manifests
and lockfile, sets `OSSIA_BUILD_STAMP` to the tag and restores the files
after packaging. Without `--release-tag`, the stamp defaults to the committed
package version prefixed with `v`. Both paths record it in `BUILD-INFO.json`.
See [build eligibility](self-update.md#channels-and-build-eligibility) for how
the stamp affects updates.

The release targets are macOS arm64, macOS x86_64 and Windows x86_64.

## Release notes

Follow the requested versions and destinations. A request to revise notes
alone does not authorize commits, pushes, new releases, installer changes
or deletion of stored artifacts.

### Review the release range

1. List published releases with `gh release list --exclude-drafts`. Look far
   enough back to find the actual predecessor of each version. For a stable
   release, use the previous stable release even if beta tags intervene.
   Include prereleases in the review only when in scope. Versions can skip
   numbers. For feed updates, also check each live `<target>/index.json`.
2. Use the target commit before tagging and the release tag afterward.
   Read `git log <previous-tag>..<target>` and compare the endpoints with
   `git diff <previous-tag> <target>`. Use issue, review or task records for
   context. Verify claims against the target source and flag uncertainty.
3. Describe what changes for someone upgrading from the previous release.
   Count each capability once in its shipped form. Omit reverted work,
   intermediate iterations and regressions introduced and fixed within the
   range. A bug fix belongs only if the previous release had the problem.

### Draft and approve

Write concise, natural English and Simplified Chinese with matching scope
and limitations, including beta status. Use these headings for the reviewed
text, omit empty groups and lead each group with its most important outcome.

| English           | 简体中文 |
| ----------------- | -------- |
| Important changes | 重要变化 |
| New features      | 新功能   |
| Improvements      | 改进     |
| Bug fixes         | 错误修复 |

Keep unrelated changes separate. Omit setup steps, option names, internals,
tests, CI, refactoring and documentation changes unless users need them.
For example, “Copy scores between libraries and across devices.” and
“支持跨乐谱库、跨设备复制乐谱。” cover the shipped feature. A drag preview
fixed during its development needs no separate entry.

Show the developer the version and complete bilingual file preview in the
conversation. Ask whether to publish that version with those notes and wait
for explicit confirmation before starting or waiting for `Check`. A general
request to release a version does not approve the wording.

If the version or notes change, preview the revised file and obtain fresh
approval. The same version and unchanged notes need no second confirmation
after `Check` or on retry.

For edits to already published releases, show each complete bilingual
replacement for review unless immediate publication is explicitly authorized.
Prior approvals stand for unchanged drafts.

### Tag message

Start the file with `Ossia <tag>` and a blank line. Use the exact tag,
including the leading `v` and any beta suffix. Write English first, then
Simplified Chinese, separated by one `<!-- lang:zh -->` on its own line.
Use matching level-two headings in the order above, each with at least one
`- ` bullet. Indent continuation lines by two spaces. Keep the message file
in a temporary directory outside the checkout.

```markdown
Ossia v0.1.0

## New features

- Copy scores between libraries and across devices.

<!-- lang:zh -->

## 新功能

- 支持跨乐谱库、跨设备复制乐谱。
```

For a maintenance-only release, use the same title and blank line followed
by just `<!-- ossia:internal-only -->`. The [formatter](../scripts/release/notes.mjs)
supplies the bilingual maintenance notice. See the
[desktop display rules](self-update.md#release-notes).

Use `--cleanup=whitespace` to preserve Markdown headings. The formatter
omits the tag title and appends the [installation instructions](../scripts/release/install-notes.mjs)
to each language. Leave those instructions out of the tag message.

### Synchronize approved revisions

Keep the published tag unchanged. For later edits, use the current GitHub
body and preserve both installation sections and `<!-- lang:zh -->`.
Wait for active release and mirror jobs to finish. Save the complete approved
body for each tag in a temporary file. Keep a copy of the original GitHub
metadata and manifests for comparison. Report missing releases, feed-only
versions or missing targets. Never create or delete entries to reconcile
them during a notes edit.

1. Update only the GitHub release body with
   `gh release edit <tag> --notes-file <file>`.
2. For each [feed target](../scripts/release/update-feed.mjs) that already
   contains the version, run the following command from the repository root.
   Process `darwin-arm64`, `darwin-amd64` and `windows-amd64` sequentially,
   one version at a time. Supply mirror credentials through the environment
   or an untracked `scripts/release/.env` using the
   [example](../scripts/release/.env.example). Never print credentials.

   ```sh
   node scripts/release/upload-update.mjs --notes-only \
     --target <target> --tag <tag> --notes-file <file> \
     --stage-dir <temporary-directory>
   ```

   The [uploader](../scripts/release/upload-update.mjs) reads the origin
   manifest and updates the existing body without uploading installers.

3. Fetch the GitHub body with `gh release view <tag> --json body --jq .body`
   and read each public manifest at `<base-url>/<target>/index.json`.
   Compare the full bodies with the approved file, including installation
   text. Verify titles, tags, release status, assets and unrelated entries
   are unchanged. Allow for CDN caching and distinguish origin checks from
   public verification.

After each release, share the final published notes in the requester's
language with the published grouping. Report versions, destinations,
verification results and any discrepancies. If synchronization fails partway
through, identify which copies succeeded and which still need updating.

## Package verification

The [package checks](../scripts/package/verify.mjs) verify the audio catalog,
bundled samples, licenses, source information and engine build ID for each
payload. They run the packaged executable with an isolated temporary `--home`.

- `--version` reports the packaged app version.
- `doctor` must report `engine.ok`.
- `serve` starts a resident backend and `/` returns the Ossia page.
- `status` reports `runtime.webBaseUrl`.
- The check waits for every starter score to appear in the library and its
  preview to reach `ready` before stopping the backend.

Intel checks run under Rosetta on the mini or natively on the hosted Intel runner.

- macOS verifies the copied `.app`, the app inside the mounted DMG and the ZIP.
- Windows silently installs the NSIS package into a temporary directory, then
  uninstalls it.

The smoke check does not launch the GUI.

## Release assets

- `ossia-darwin-arm64.dmg`
- `ossia-darwin-arm64.zip`
- `ossia-darwin-amd64.dmg`
- `ossia-darwin-amd64.zip`
- `ossia-windows-amd64.exe`
- `ossia-sound-<instrument>-<revision>.zip` for each sound pinned to this tag
- `SHA256SUMS` including the sound archives attached to this release

GitHub provides source archives for the release tag. Each installation includes
its platform's license tree, `SOURCE-MANIFEST.json`, `THIRD-PARTY-NOTICES.md`,
and `BUILD-INFO.json` under its resources `licenses` directory. The source
manifest identifies the exact commit and its GitHub archive URL.
Release builds are unsigned. macOS builds are also unnotarized.

## Sound packs

Keep the piano recordings in the desktop payload. For a new or changed
optional sound, check its attribution and redistribution terms, then run
`node scripts/audio/packs.mjs .bench/sounds <release-tag>` before tagging.
Commit the updated `scripts/audio/sounds.json` with the source recordings and
mapping. The last entry for an instrument selects its current revision. Keep
earlier entries for installed versions. If the planned tag changes, update
the tag on unpublished entries only.

Run `node scripts/audio/packs.mjs .bench/sounds` without a tag to reproduce and
verify every current archive without changing the lock. The pre-publication
call builds the pinned archives from the tagged sources, uploads new immutable
objects to the Ossia mirror and verifies reused GitHub URLs. Only archives
pinned to this tag are attached to the GitHub release. The workflow checks
both public sources with HEAD requests after publication. It checks file
sizes and availability. The pack builder and the desktop app verify each
archive’s SHA-256 digest.

## Update feed publication

The mirror copies the published GitHub release body into `releases[].body`
for each target.
See the [manifest format](self-hosted-mirrors.md#manifest-request) for required
fields and the [desktop updater guide](self-update.md) for source selection,
channels and installer verification.

Feed publication runs serially across workflow runs. Each target is updated
individually. The uploader uses the global acceleration endpoint to read the
current manifest from object storage, upload the assets and publish the merged
manifest last. An existing version cannot change its installer digest.

If the GitHub release is public but the feed upload failed, rerun
`Publish mirror` or dispatch it with the published tag. Both paths skip
uploads if a higher release tag exists.

```sh
gh workflow run publish-mirror.yml --ref main -f tag=v0.1.0
```

## Download redirects

The [website](../website/assets/site.js) and the
[setup Skill](../skills/ossia-setup/SKILL.md) use `/<target>/latest/<asset>`
for installer downloads from the Ossia mirror. The
[EdgeOne function](../scripts/release/edge-latest.js) reads `/<target>/index.json`
and returns a 302 redirect to the latest stable installer.

Publishing a new manifest updates the redirect automatically. Redeploy the
function to EdgeOne only when its routes or logic change.

## Website deployment

Run `pnpm dev:website` for local development, `pnpm build:website` to build into
`website/dist/`, and `pnpm preview:website` to preview the build.

The [website workflow](../.github/workflows/pages.yml)
runs on pushes to `main` that match its path filters or on manual dispatch.
It builds once and publishes the same output to GitHub Pages and the Ossia
object store. Mirror uploads use the existing `OSSIA_RELEASES_*` secrets and retain
old objects. HTML and fixed-path assets are cached for 60 seconds. Hashed assets
are cached for one year with `immutable`. GitHub Pages controls its own cache
headers. Run `Deploy website` manually to retry either deployment.
