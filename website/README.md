# Ossia website

Run these commands from the repository root with Node.js 24 and pnpm.

```sh
pnpm install --frozen-lockfile
pnpm dev:website
pnpm build:website
pnpm preview:website
```

The production build writes a self-contained site to `website/dist`.
Serve that directory with a static file server. Each score URL has its own
`index.html` so direct links and reloads work on GitHub Pages. Building the
website only requires Node.js and the checked-in assets and viewer protocol.

## Navigation

The overview (`/`), use cases (`/cases/`), catalog (`/scores/`) and
downloads (`/download/`) share the header and footer in `partials/`.
Vite inserts them before it resolves assets and marks the current link
with `aria-current="page"`. The download page includes the installation
guide at `/download/#guide`. The overview and download page share the
agent prompt in `partials/setup.html`.

## Score collection

Use the [score publishing guide](../docs/score-examples.md) to add a score to
`website/public/scores/<slug>/`. Refresh the browser after adding,
updating or removing a score. The development server watches the score
directory and refreshes the catalog, viewer routes and audio banks together.
The build creates the bilingual `/scores/` page and an entry for each score at `/scores/<slug>/`.
The catalog uses the first engraved page as a preview. The single-score
page loads the React viewer, score data and samples independently of the
marketing pages. Only the audio banks used by published scores ship.

`index.html` links to the score collection.

## Verification

Run `pnpm exec vp test run tests/scripts/website-*.test.mjs` to verify the
site entries, score links, audio resources, translations and setup guide.
Run `pnpm test:website` with Google Chrome installed to build the website and
exercise the viewer in Playwright. Check both languages and the catalog at
wide and narrow viewport sizes in the production preview.
