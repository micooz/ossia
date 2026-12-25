# Publishing a score example

Start Ossia with the library that contains the score. Open the saved version,
check every page and listen to the parts with the intended instruments. Use
only music, engraving and samples cleared for public distribution. Browsers
receive the page artwork and performance data even when the export button
is disabled.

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
Document state, version history, diagnostics, LilyPond, MIDI and PDF files
stay out of the public directory.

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
  "categories": ["piano"],
  "order": 60
}
```

The optional `categories` array accepts distinct keys from `piano`, `guitar`,
`jianpu` and `ensemble`. A duet in numbered notation can use
`["jianpu", "ensemble"]`. It appears once in All and in both filters.
Scores without categories appear only in All. Empty filters stay hidden.

Use a nonnegative integer `order` to place a score in the catalog and
viewer menu. Smaller values appear first. Unranked scores follow ranked
ones. Ties sort by slug. Filtering preserves this order.

The remaining fields are generated. Schema version 1 uses `geometry.json`,
`playback.json` and numbered `pages/1.svg` files. The first page doubles as
the catalog cover. The revision covers all these resources, so a label-only
change preserves the revision. Do not format or edit the generated resources
by hand. Keep additional files outside the public score directory.

## Sources for traditional melodies

The guitar and Jianpu arrangements use the printed melodies in
[The Baby’s Opera](https://www.gutenberg.org/files/25418/25418-h/25418-h.htm)
([1877 edition](https://library.si.edu/donate/adopt-a-book/babys-opera)).

| Score            | Printed melody                                                                                       |
| ---------------- | ---------------------------------------------------------------------------------------------------- |
| `lavenders-blue` | [Lavender’s Blue, p. 17](https://www.gutenberg.org/files/25418/25418-h/images/lavender.jpg)          |
| `three-ships`    | [I Saw Three Ships, p. 18](https://www.gutenberg.org/files/25418/25418-h/images/threeshipsmusic.jpg) |
| `black-sheep`    | [Baa! Baa! Black Sheep, p. 38](https://www.gutenberg.org/files/25418/25418-h/images/baabaa.jpg)      |
| `mulberry-bush`  | [The Mulberry Bush, p. 10](https://www.gutenberg.org/files/25418/25418-h/images/mulberrymusic.jpg)   |

The trios use the melodies in [Christmas Carols](https://www.gutenberg.org/files/72492/72492-h/72492-h.htm)
(1922), edited by L. Edna Walter with harmonizations by Lucy E. Broadwood.

| Score       | Printed melody                                                                                           |
| ----------- | -------------------------------------------------------------------------------------------------------- |
| `wenceslas` | [Good King Wenceslas](https://www.gutenberg.org/files/72492/72492-h/images/wenceslas_music.jpg)          |
| `god-rest`  | [God Rest You Merry, Gentlemen!](https://www.gutenberg.org/files/72492/72492-h/images/godrest_music.jpg) |

## Verify the site

```sh
pnpm exec vp test run tests/scripts/website/
pnpm build:website
pnpm preview:website
```

Check the collection and direct score URL in both languages. Refresh the
single-score page and try auditioning notes, looping a selection, changing
speed and enabling the metronome. Inspect the network panel with the local
backend stopped. All viewer requests should resolve to static resources.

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
