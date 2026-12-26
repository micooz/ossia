# Self-hosted download mirrors

This document defines the HTTP interface for Ossia updates, instrument sounds and model services.
The backing storage, web server, framework and CDN are implementation details;
any HTTPS server that implements these requests and responses is compatible.

Settings → About selects the official source or the Ossia source. The official
source uses GitHub Releases for updates and sound packs, and the original hosts
for model service files.
Each download keeps the source selected when it starts. Failures do not fall
back automatically; switch sources manually before trying again.

## Community channels

Serve the [signed community directory](../community/README.md) at
`/community/community.json` and its PNG files under `/community/images/`.
Preserve the exact bytes. Publish and verify images before replacing the
directory. Revalidate the directory on each request. Image names contain the
SHA-256 digest and may be cached indefinitely.

## File transfers

For installers, sound packs and model dependencies, serve the uncompressed
HTTP representation of the asset with its exact byte length. Support `HEAD`
for availability checks. The desktop client selects a per-file request
limit based on the expected file size.

| File size              | Concurrent requests |
| ---------------------- | ------------------: |
| Below 4 MiB            |                   1 |
| 4 MiB to below 16 MiB  |                   2 |
| 16 MiB to below 64 MiB |                   4 |
| 64 MiB and above       |                   8 |

The desktop process shares 12 active download requests across application
updates, sound packs and model dependencies. Files with fewer active
requests get priority. Files with equal counts take turns. When all slots
are in use, a resumable range can yield a slot after writing another MiB
if at least one MiB remains and another file needs capacity. It resumes
at the saved offset without spending a retry. Waiting between retries
does not occupy a slot.

Resumed downloads keep their saved range boundaries within these limits.
A server supporting `Range` must return `206` with a matching `Content-Range`
including the full size. If the first request returns `200`, the client
uses that complete response. Only servers supporting ranges can resume
interrupted transfers.

Each range can retry up to three times on network interruptions, incomplete
responses, HTTP 408, 429 or 5xx. On a fresh parallel transfer, if all but one
range finish and the last is still below halfway after five seconds of
receiving its current response body, the client can spend one retry to
reconnect at its current offset. Queue time is excluded and a new response
restarts the timer. Ossia checks the final size and SHA-256 before installation.

## Application updates

### Endpoints

The client requests one manifest for its current target:

```http
GET <base-url>/<target>/index.json
```

It then downloads the selected installer from the URL advertised by the
manifest. The installer URL may be relative to the manifest URL or absolute.
Both the manifest and installer must be reachable over HTTPS without
authorization.

Release targets and canonical installer names:

| Target          | Asset                     |
| --------------- | ------------------------- |
| `darwin-arm64`  | `ossia-darwin-arm64.zip`  |
| `darwin-amd64`  | `ossia-darwin-amd64.zip`  |
| `windows-amd64` | `ossia-windows-amd64.exe` |

### Manifest request

Request headers:

```http
Accept: application/json
```

A successful response must use an HTTP 2xx status and
`Content-Type: application/json`. A missing target manifest should return 404.

The response body is:

```json
{
  "schemaVersion": 1,
  "target": "darwin-arm64",
  "releases": [
    {
      "version": "0.2.0",
      "prerelease": false,
      "body": "<!-- lang:zh -->\n...",
      "assets": [
        {
          "name": "ossia-darwin-arm64.zip",
          "url": "0.2.0/ossia-darwin-arm64.zip",
          "size": 51085793,
          "digest": "sha256:..."
        }
      ]
    }
  ]
}
```

Manifest fields:

- `schemaVersion` must be `1`. Unknown values are rejected.
- `target` must equal the target requested in the URL.
- `releases` is the candidate list for that target. Newest-first order is
  recommended; the client also sorts by SemVer.
- `releases[].version` is the version without a leading `v`.
- `releases[].prerelease` controls stable-channel visibility. The stable channel
  excludes prereleases and versions with a pre-release suffix.
- `releases[].body` contains optional bilingual release notes. Use
  `<!-- lang:zh -->` to separate English and Chinese.
- `releases[].assets` lists downloadable files for that release.
- `assets[].name` is the complete file name selected by the client. It must
  match the platform table above.
- `assets[].url` is resolved relative to the manifest URL unless absolute.
- `assets[].size` is the exact byte length.
- `assets[].digest` is mandatory and uses `sha256:<64 lowercase hex>`.

The client filters releases by channel, selects the highest compatible version,
downloads the matching asset, verifies its size and SHA-256, and only then stages
it for installation.

### Installer response

The installer endpoint must return:

- an HTTP 2xx status;
- the exact bytes described by the manifest;
- a `Content-Length` matching `assets[].size`;
- HTTPS for the final response, including after redirects.

`HEAD`, byte-range requests and redirects are supported; the final response must
still use HTTPS. Clients may cache immutable versioned installers. A short cache
lifetime is appropriate for `index.json` because it changes when releases are
added.

### Hosting behavior

The server only needs to provide the manifest and installer bytes. It does not
need a release API, authentication, database or specific storage product.

Keep historical installers at stable URLs. Return 404 for missing objects and do
not rewrite an existing version to different bytes; the client treats versions
as immutable and verifies every download against the manifest digest.

### Verification

```sh
curl -fsSI https://<your-host>/<target>/index.json
curl -fsS https://<your-host>/<target>/index.json
curl -fsSI https://<your-host>/<target>/<version>/<installer>
curl -fsS -o /tmp/ossia.zip \
  https://<your-host>/<target>/<version>/<installer>
shasum -a 256 /tmp/ossia.zip
```

Compare the downloaded SHA-256 with `assets[].digest`.

## Instrument sounds

Serve each optional sound pack at
`GET <base-url>/dependencies/sounds/<id>/<revision>/<file>`. The client pins the
exact ZIP size and SHA-256 in [the sound lock](../scripts/audio/sounds.json).
The official URL is
`https://github.com/micooz/ossia/releases/download/<tag>/<file>`. Keep both
URLs immutable, including older revisions. The ZIP contains its mapping,
OGG and MP3 recordings, attribution and any accompanying license files.

## Model service dependencies

The Ossia source serves pinned Audiveris installers, Tesseract language data,
Copisteria, homr, Real-ESRGAN, Beat This!, Piano Transcription and MuScriptor model files at `GET <base-url>/dependencies/<project>/<version-or-revision>/<original-file-name>`.
The client verifies the expected size and SHA-256 before installation. The
dependency manifest provides the exact upstream URLs, object paths and checksums:

```sh
cargo run -p ossia-backend --bin dependency-manifest
```

Keep historical objects at their original URLs so older clients remain usable.
Publish required third-party notices under `dependencies/notices/`; the index
maps each manifest group to an immutable, SHA-256-named notice file.

Model updates are selected by the application release, not by polling upstream.
Keep each compatible installed release in the model's backend release catalog,
including its files, checksums, directory layout and worker interface. Append
the new target and keep the previous worker compatible until users can update.
The dependency manifest contains the target artifacts only. Verify inference
with both old and new exports and test a failed update before publishing the
new client. After a successful update, Ossia removes old managed files once
active jobs release them. A resident backend with different model manifests must be restarted after its
current work finishes before a model update can start.

## Publishing mirrors

### Instrument sounds

The Release workflow stages new mirror objects and checks availability and
size on both public sources with HEAD requests. The build and desktop installer
verify archive hashes. To recheck the current set against a published release, run
`node scripts/release/sounds.mjs <tag>` without a staging directory.

### Model service dependencies

Review the license, source, redistribution conditions and required attribution
for each exact artifact before publication. Record each review in a private
JSON file with an entry for every `group` in the manifest:

```json
{
  "audiveris": {
    "redistribution": true,
    "evidence": "URL or record establishing redistribution terms",
    "notice": "Required copyright, license, attribution and source information"
  }
}
```

Add entries for every manifest group, including `tessdata`, `copisteria`, `homr`, `realesrgan`,
`beat-this`, `mobimml-piano` and each `muscriptor/<repository>` group. Do not
approve a group without verifying its terms. MuScriptor models have
non-commercial restrictions and additional conditions; review each converted
model individually.

Configure the `OSSIA_RELEASES_*` variables used by the update publisher, then:

```sh
node scripts/release/mirrors.mjs publish-dependencies --reviews=/path/to/reviews.json --stage-dir=/path/to/stage --dry-run
node scripts/release/mirrors.mjs publish-dependencies --reviews=/path/to/reviews.json --stage-dir=/path/to/stage
node scripts/release/mirrors.mjs verify-dependencies
node scripts/release/mirrors.mjs verify-dependencies --full
```

The publisher checks all reviews before uploading. For an existing object, it
checks public availability and Content-Length without downloading it. For a
missing object, it verifies a staged file or downloads and verifies the official
file. After uploading, it verifies the file through the global acceleration
endpoint and checks the public mirror with HEAD. The dry run uses public HEAD
requests to identify existing objects and stages missing files
without uploading. Existing objects are assumed immutable; a same-size content
change is only detected by a full verification. If post-upload verification
fails, investigate and run the full verification before releasing a client;
rerunning the publisher alone does not recheck existing object contents.
Serialize publisher runs: checking object existence and uploading are separate
requests. Notices are stored at
`dependencies/notices/<group>/<sha256>.txt` and listed in
`dependencies/notices/index.json`.

The Release workflow runs `verify-dependencies` before publishing the GitHub
release. It uses HEAD requests to check that each pinned object is publicly
accessible and has the expected Content-Length. This does not verify object
bytes: the publisher performs that full check after upload, and
`verify-dependencies --full` can repeat it when needed. Publish and fully verify
any new or changed dependency before releasing a client that references it.
Retain versioned objects without modification.

An inaccessible object or incorrect length blocks the release, including when
the official source works. HEAD checks cannot detect changed
contents of the same length, a server that answers HEAD but fails GET, or prove
license permission; the client still checks size and SHA-256 when downloading.

### Application updates

The release workflow publishes GitHub assets first. The update-feed workflow
then verifies those assets and invokes the same mirror entry point:

```sh
node scripts/release/mirrors.mjs publish-updates --tag v0.2.0 --asset-dir /path/to/assets --notes-file /path/to/notes.md --stage-dir /path/to/stage
```

Supply the five release installers and their original `SHA256SUMS` in
`--asset-dir`. The publisher checks the installers and copies the same file
to `<base-url>/<target>/<version>/SHA256SUMS` before publishing each manifest.
Use the version from the installer URL without a leading `v`. Match the exact
installer filename in the checksum file, which also covers other platforms.

Add `--dry-run` to validate and stage the update manifests without uploading.
