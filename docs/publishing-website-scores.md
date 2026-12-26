# Publish scores on the Ossia website

Use this guide to add, update or remove a score at `/scores/<slug>/`.
The [publisher](../scripts/website/scores.mjs) writes local files under
`website/public/scores/<slug>/`. It does not commit, push or deploy.

## Check what you can publish

Before adding a score or changing its edition, check each layer separately.

- **Music and lyrics.** Identify the work, its authors and the basis for
  public display and playback. Check any lyrics you include.
- **Arrangement and edition.** Verify the exact version you used. A public
  domain composition can have a modern arrangement or licensed engraving.
  Keep the source citation, attribution, license and required change notices.
  Credit transcription, engraving and arrangement according to the work done.
  For a software credit, use `Engraved with Ossia · https://ossia.apporz.com`.
- **Samples.** Check redistribution terms for each new sound bank. The build
  ships the selected Ogg and MP3 samples, credits and notices under `audio/`.
- **Editable source.** Check source redistribution separately before enabling
  [desktop import](#publish-editable-source).

If public display or playback rights are unclear, keep the score in the
private library. Even with import and export disabled, browsers receive
the full SVG pages and performance data. Automated checks validate files
and metadata. They cannot establish permission to publish.

## Add or update a score

Open the saved score in Ossia. Review every page and listen to each part.
Set `DOCUMENT_ID` to the `documentId` in the local URL. From the repository
root with [Node.js 24 and dependencies](../website/README.md), choose one
command. Append `--port 3211` for the development library or use the port
in the URL (default 3212).

```sh
pnpm website:score:add --document "$DOCUMENT_ID" --slug my-score --zh '曲名' --en 'Title'
pnpm website:score:update --document "$DOCUMENT_ID" --slug my-score
```

- **Add** requires both titles and a new, permanent slug (1–128 lowercase
  ASCII letters or digits, with single hyphens allowed between groups).
- **Update** keeps the slug, labels, order, rights and import setting. Pass
  `--zh` or `--en` to replace a title. Review retained fields if the edition changes.

Both commands require a clean render of the current head. Use
`--version "$HEAD_VERSION_ID"` to guard against a changed head. This
option cannot select a historical version.

### Publish editable source

New scores omit source by default. Append `--import on` to either command
to publish `score.ly` and enable **Open in Ossia**. On update, explicitly
pass `--import off` to remove both. Recheck this choice when replacing a
score under an existing slug.

Review the complete file, including comments and Scheme. Use self-contained
UTF-8 up to 16 MiB without external includes, local paths or private data.
The source hash checks consistency with the render. It cannot establish
that the program is safe to compile.

Anyone can fetch `/scores/<slug>/score.ly`. Keep downloaded `.ossia` files
private because they can include personal annotations and practice data.
See [desktop import](../packages/desktop/README.md#opening-a-published-score)
for direct opens and offline files.

## Edit the manifest

Edit catalog metadata in `manifest.json` after generation.

- Use bilingual `subtitle` for the arrangement, `source` for the collection
  or game and `author` for the composer or traditional attribution.
- Pick distinct `categories` from `piano`, `guitar`, `jianpu` and `ensemble`.
  Uncategorized scores appear only in All.
- The catalog and viewer sort by descending `order`, then by slug.
  Add assigns the next number. Unnumbered scores appear last.

Leave generated files and fields untouched. Only `geometry.json`,
`playback.json` and `pages/*.svg` determine the revision used for browser
annotations. Keep extra files outside the public directory.

### Record rights

For a verified public domain composition, add `author` and `rights` to
enable the copyright dialog. The publisher accepts missing `rights` and
only supports `public-domain` when present. Never apply that value to a
protected work licensed for publication.

Example from the [Goldberg Aria manifest](../website/public/scores/goldberg-aria/manifest.json)

```json
{
  "subtitle": {
    "zh": "钢琴独奏",
    "en": "Solo piano"
  },
  "author": {
    "zh": "约翰·塞巴斯蒂安·巴赫",
    "en": "Johann Sebastian Bach"
  },
  "categories": ["piano"],
  "rights": {
    "composition": "public-domain",
    "edition": "Mutopia No. 979, based on the Bach-Gesellschaft edition",
    "sourceUrl": "https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=979",
    "adaptation": {
      "zh": "Ossia 将 LilyPond 语法从 2.16.1 更新至 2.27.6，并调整了两页的排版。原版和本版均适用上述许可协议。",
      "en": "Ossia updated the LilyPond syntax from 2.16.1 to 2.27.6 and balanced the two-page layout. The license covers both editions."
    },
    "license": {
      "credit": "© 2013 JD Erickson · The Mutopia Project",
      "name": "CC BY-SA 3.0 Unported",
      "url": "https://creativecommons.org/licenses/by-sa/3.0/"
    }
  }
}
```

Only `rights.adaptation` needs both languages. Cite the exact edition in
`edition` and `sourceUrl`. Include `license` when applicable and use HTTPS
links. Omitting `license` makes no claim about reuse of the edition.

## Remove a score

Remove its entire directory under `website/public/scores/`. Hiding a card
leaves direct asset URLs accessible. Keep the local library copy unless
its removal is also requested. Check for links to the old slug.

## Verify the result

```sh
pnpm exec vp test run tests/scripts/website/ tests/scripts/website-*.test.mjs
pnpm build:website
pnpm preview:website
```

1. Review the changed public files for personal data, credits and license
   notices. Check the catalog cover (page one), filters and direct URL in
   Chinese and English, on desktop and mobile.
2. Reload the score. Check page layout, sound, repeats, looping, speed and
   metronome. Verify the copyright dialog, links and both statements where
   applicable. The viewer should work without a local backend.
3. For editable scores, follow the [import checks](verify.md#open-in-ossia).
   Direct opens fetch the official publication. Check unpublished source
   locally using the downloaded file in an isolated library.
4. For removals, check the catalog and `website/dist/scores/`. After deployment,
   confirm the old page, SVGs, JSON files and any published source return 404.

When committing, include the complete score directory change. See the
[website guide](../website/README.md#verification) for browser tests.
