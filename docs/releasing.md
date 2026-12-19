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
   The EdgeOne function in `scripts/release/edge-latest.js` redirects each
   platform's `latest` download URL to the newest stable version in its manifest.
   Deploy the function to EdgeOne when its routes change.

Packaging requires a clean Git working tree. Release version injection happens
after this check and the original files are restored when packaging ends.

The release targets are macOS arm64, macOS x86_64 and Windows x86_64.

## Package verification

Every platform uses one post-package smoke check. The script restores an
installed payload from the final artifact, then runs the packaged executable
with an isolated temporary `--home`:

- `--version` reports the packaged app version.
- `doctor` confirms the bundled engine, converters and LilyPond can run.
- `serve` starts a resident backend and `/` returns the Ossia page.
- `status` reports a `runtime.webBaseUrl`, then the backend is stopped.

Each target is built and checked on its native runner, so this executes the
target platform's own binary.

Payload restoration:

- macOS verifies the copied `.app`, the app inside the mounted DMG and the ZIP.
- Windows silently installs the NSIS package into a temporary directory, then
  uninstalls it.

The check also verifies the installed license and source materials. It does not
automate GUI startup, code signing or notarization.

## Release assets

Release assets:

- `ossia-darwin-arm64.dmg`
- `ossia-darwin-arm64.zip`
- `ossia-darwin-amd64.dmg`
- `ossia-darwin-amd64.zip`
- `ossia-windows-amd64.exe`
- `ossia-sound-<instrument>-<revision>.zip` for each new or changed sound
- `SHA256SUMS` including the sound archives attached to this release

GitHub provides source archives for the release tag. Each installation includes
its platform's license tree, `SOURCE-MANIFEST.json`, `THIRD-PARTY-NOTICES.md`,
and `BUILD-INFO.json` under its resources `licenses` directory. The source
manifest identifies the exact commit and its GitHub archive URL. Test packages
are unsigned and not notarized.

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
sizes and availability. The build and desktop installer verify SHA-256.

## Self-update

New desktop installations default to GitHub and can switch to the Ossia source.
Ossia checks and downloads are anonymous. A fine-grained GitHub token
with read-only **Contents** access to `micooz/ossia` is used only when GitHub is
selected.
Custom installations can host a compatible mirror as described in
[`self-hosted-mirrors.md`](self-hosted-mirrors.md).

The package script always sets `OSSIA_BUILD_STAMP` to the canonical tag derived
from the package version. An explicitly supplied value must match that version.
The release workflow supplies the annotated tag, while local packaging of the
committed version needs no separate environment variable. `BUILD-INFO.json` records
the resulting `buildStamp`. Stable releases are offered on the stable and beta
channels; pre-releases are offered only on beta.

The updater consumes the ZIP, NSIS and `SHA256SUMS` assets. DMGs are
manual-install artifacts.

For each target, include the generated release notes in the update manifest.
The About dialog reads release content from the manifest body.
The update feed contains installers. Corresponding source is available from the
GitHub release, and third-party materials are included in each installation.

Feed publication runs serially across workflow runs. Each target is updated
individually. The uploader uses the global acceleration endpoint to read the
current manifest from object storage, upload the assets and publish the merged
manifest last. If publication fails, rerun `Publish mirror` or start it manually
with `gh workflow run publish-mirror.yml --ref main -f tag=<tag>`. GitHub Release
remains available independently of the feed. An existing manifest entry cannot
be replaced with a different installer digest under the same version.

Run `pnpm dev:website` for local development, `pnpm build:website` to build into
`dist/website/`, and `pnpm preview:website` to preview the build. The website
workflow builds once and publishes the same output to GitHub Pages and the Ossia
object store. Mirror uploads use the existing `OSSIA_RELEASES_*` secrets and retain
old objects. HTML and fixed-path assets are cached for 60 seconds; hashed assets
are cached for one year with `immutable`. GitHub Pages controls its own cache
headers. Run `Deploy website` manually to retry either deployment.
