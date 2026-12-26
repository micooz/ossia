# Publishing a score example

Start Ossia with the library that contains the score. Open the saved version,
check every page and listen to the parts with the intended instruments. Use
only music, engraving and samples cleared for public distribution. Browsers
receive the page artwork and performance data even when the export button
is disabled.

For an Ossia engraving credit, use `Engraved with Ossia · https://ossia.apporz.com`
on the first page. Preserve the original copyright and license notices.

## Generate a score directory

Run from the repository root with Node.js 24 and dependencies installed.
Use the document ID in the local score URL. The publisher reads from the
local backend at port 3212. Pass `--port 3211` for the development backend
or specify the port shown in the local URL.

```sh
pnpm website:score:add --document <document-id> --slug my-score --zh '曲名' --en 'Title'
```

Choose a permanent slug using lowercase ASCII letters, digits and single
hyphens. This produces `website/public/scores/my-score/` and the website
build creates the page at `/scores/my-score/`. The publisher reads only the
current clean render. Pass `--version <head-version-id>` to reject a changed
document head. A missing render, empty performance or unavailable sample
bank stops publication.

The publisher reads the page list, geometry and performance for one render.
It applies compatible per-part sounds before selecting the sample banks.
It removes source excerpts from selection labels, strips active SVG content
and drops editing links. Numerical source positions support hit testing.
Document state, version history, diagnostics, MIDI and PDF files stay out of
the public directory. By default, the publisher omits LilyPond source too.

## Allow importing an editable score

Use `--import on` with either publishing command only for reviewed, trusted
scores cleared for source redistribution.

```sh
pnpm website:score:update --document <document-id> --slug my-score --import on
```

Updates retain this choice until `--import off` removes the source and the
import action. Enable this only after the supporting desktop build is available.
The publisher reads the selected document's local `score.ly`, checks its
SHA-256 against the clean render, and includes it alongside the static assets.
The manifest's optional `import` entry records the filename, digest and
compatible instrument overrides. Changing this setting alone preserves
browser practice data for the current engraving.

The source is public at `/scores/my-score/score.ly`, even without a menu
download. Review the complete file, including comments and Scheme, before
publication. Use self-contained UTF-8 source up to 16 MiB without external
includes, local paths or private resources. Hash verification cannot establish
whether a program is safe to compile.

**Open in Ossia** starts the desktop app, which fetches the published source
from the official site. A one-time loopback connection transfers the practice
snapshot. If the browser blocks it, download the `.ossia` package and
open it with Ossia. The website fetches and verifies the source at download
time. The gzip-compressed file contains the UTF-8 LilyPond source, both titles, instrument
overrides and private practice data. Anyone with this file can read the
source and annotations. Compression provides no encryption. Keep it private.

Ossia can import this file offline, even after the published score changes.
Only confirm compilation of files from a trusted source. The embedded digest
detects corruption but does not authenticate the publisher.
Opening the same score again selects the active library copy without replacing
its state. A copy in the trash stays there when a new copy is imported.

## Update a score

```sh
pnpm website:score:update --document <document-id> --slug my-score
```

An update preserves the slug and existing labels. Use `--zh` or `--en` to
replace a title. Both commands stage and validate a complete directory before
installing it. They do not commit, push or deploy.

The catalog uses the bilingual `title` and the first engraved page. Add
optional labels in `manifest.json`. Use `subtitle` for the arrangement,
`source` for the game, collection or other origin, and `author` for the
composer. Omit unknown credits. Keep the title free of repeated credits.

```json
{
  "subtitle": { "zh": "钢琴独奏", "en": "Solo piano" },
  "source": { "zh": "《影之刃零》", "en": "Phantom Blade Zero" },
  "author": { "zh": "薄彩生", "en": "薄彩生" },
  "categories": ["piano"]
}
```

The optional `categories` array accepts distinct keys from `piano`, `guitar`,
`jianpu` and `ensemble`. A duet in numbered notation can use
`["jianpu", "ensemble"]`. It appears once in All and in both filters.
Scores without categories appear only in All. Empty filters stay hidden.

The catalog, category filters and viewer menu show the newest additions
first. `website:score:add` assigns the next increasing `order` number.
`website:score:update` keeps the original number. Ties sort by slug and
scores without a number appear last.

The remaining fields are generated. Schema version 1 uses `geometry.json`,
`playback.json` and numbered `pages/1.svg` files. The first page doubles as
the catalog cover. The revision covers all these resources, so a label-only
change preserves the revision. Do not format or edit the generated resources
by hand. Keep additional files outside the public score directory.

## Credit a public domain composition

For a verified public domain composition, set the bilingual `author` and
add `rights` to its manifest. The title bar shows copyright information when
this record is present. Within `rights`, only `adaptation` takes both `zh` and
`en` text. Both languages share the citation, links and license details.
Updates preserve the record, so review it whenever the source edition changes.

```json
{
  "rights": {
    "composition": "public-domain",
    "edition": "Mutopia No. 979, based on the Bach-Gesellschaft edition",
    "sourceUrl": "https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=979",
    "adaptation": {
      "zh": "Ossia 更新了 LilyPond 语法，并调整了两页的排版。",
      "en": "Ossia updated the LilyPond syntax and balanced the two-page layout."
    },
    "license": {
      "credit": "© 2013 JD Erickson · The Mutopia Project",
      "name": "CC BY-SA 3.0 Unported",
      "url": "https://creativecommons.org/licenses/by-sa/3.0/"
    }
  }
}
```

The public domain designation applies to the composition. Include the
edition’s `license` when applicable, and preserve attribution, change
notices and license links in distributed source files. Use HTTPS links.
An absent license field makes no claim about reuse of the edition.

## Verify the site

```sh
pnpm exec vp test run tests/scripts/website/
pnpm build:website
pnpm preview:website
```

Check the collection and direct score URL in both languages. Refresh the
single-score page and try auditioning notes, looping a selection, changing
speed and enabling the metronome. Inspect the network panel with the local
backend stopped. Before clicking **Open in Ossia**, all viewer requests
should resolve to static resources.

Review the staged public files and confirm titles, credits and any printed
personal information are suitable for publication. The build validates
render consistency, page hashes and audio metadata. It collects only the
banks used by published scores and ships their Ogg and MP3 samples, source
credits and license notices under `audio/`. Check these notices and the
source license before adding a new bank. The automated checks verify
metadata and file presence, not redistribution rights.

Commit the complete score directory together. See the
[website guide](../website/README.md) for the homepage link and local
development workflow.
