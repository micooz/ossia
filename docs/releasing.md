# Releasing Ossia

## GitHub setup

The release workflows expect the repository `micooz/ossia`, with `main` as the release branch. Configure:

- `DEEPSEEK_API_KEY` repository secret for bilingual release notes.
- `OSSIA_RELEASES_URL`, `OSSIA_RELEASES_BUCKET`, `OSSIA_RELEASES_REGION`,
  `OSSIA_RELEASES_SECRET_ID` and `OSSIA_RELEASES_SECRET_KEY` repository secrets for
  the Ossia release mirror. `OSSIA_RELEASES_PREFIX`, `OSSIA_RELEASES_SECURITY_TOKEN`
  and `OSSIA_RELEASES_ACL` are optional secrets.

Set the DeepSeek key without putting it in shell history:

```sh
gh secret set DEEPSEEK_API_KEY --repo micooz/ossia
```

`Check` runs on pull requests and `main` pushes. Include `[skip ci]` in a
commit message to skip workflows triggered by that push or pull request,
including `Check` and website deployment. A release requires a successful
`Check` for the tagged commit. Manually dispatched workflows are unaffected.
Skipped required checks can remain pending and block pull request merges.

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
is needed, push it to `main` and wait for the full `Check` to pass. Move the
annotated tag to that commit and push it with an explicit lease against the
previously verified remote tag object ID. This starts a new `Release` run.

## Release flow

1. Push to `main`. `Check` validates on macOS arm64 and Windows x86_64,
   including browser regression tests on both platforms. Create and push an
   annotated tag for the commit to release:

   ```sh
   git tag -a v0.1.0 -m "Ossia v0.1.0" <commit>
   git push origin v0.1.0
   ```

   For a new release, choose a version above all existing release tags.
   The tagged commit must be an ancestor of `main`.

2. `Release` validates the annotated tag. Each package build temporarily injects
   the tag version into the manifests and lockfile.
3. Release waits for the latest successful `main` Check for the exact tagged
   commit. DeepSeek notes and offline documentation generation run in parallel;
   all platform builds use the generated documentation artifact.
4. Each build installs or extracts its installable artifacts and runs the same
   packaged smoke check.
5. `Release` calls `Publish mirror` with `sounds_tag` to stage and verify
   sound packs for the checked tag. This step leaves installer manifests untouched.
6. The publish job creates a draft, verifies its exact asset set, publishes it
   as a Pre-release or Latest release and checks both public sound sources.
7. After `Release` succeeds, `Publish mirror` verifies the published release and
   uploads versioned assets for all targets, including the macOS DMG downloads.
   Each target directory contains the release's original `SHA256SUMS` at
   `<target>/<version>/SHA256SUMS` alongside its installers. The mirror checks
   all five installers against that file before uploading any target.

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

| English      | 简体中文 |
| ------------ | -------- |
| New features | 新功能   |
| Improvements | 改进     |
| Bug fixes    | 错误修复 |

Keep unrelated changes separate. Omit setup steps, option names, internals,
tests, CI, refactoring and documentation changes unless users need them.
For example, “Copy scores between libraries and across devices.” and
“支持跨乐谱库、跨设备复制乐谱。” cover the shipped feature. A drag preview
fixed during its development needs no separate entry.

Show the complete bilingual draft for each version in the review conversation
before tagging or editing a release unless immediate publication is explicitly
authorized. Prior approvals stand. Submit only new or materially changed drafts
for further review.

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

Each target runs these checks on a native runner.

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
`dist/website/`, and `pnpm preview:website` to preview the build.

The [website workflow](../.github/workflows/pages.yml)
runs on pushes to `main` that match its path filters or on manual dispatch.
It builds once and publishes the same output to GitHub Pages and the Ossia
object store. Mirror uploads use the existing `OSSIA_RELEASES_*` secrets and retain
old objects. HTML and fixed-path assets are cached for 60 seconds. Hashed assets
are cached for one year with `immutable`. GitHub Pages controls its own cache
headers. Run `Deploy website` manually to retry either deployment.
