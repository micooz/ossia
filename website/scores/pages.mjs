import { readFileSync } from 'node:fs';
import { extname, join, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

import { audioFiles, readScores, scoreCategories } from '../../scripts/website/scores.mjs';

const template = 'scores/_viewer/index.html';
const language = readFileSync(new URL('../assets/language.js', import.meta.url), 'utf8');

function escapeHtml(text) {
  return text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('"', '&quot;');
}

function bilingual(text) {
  return `<span lang="en">${escapeHtml(text.en)}</span><span lang="zh">${escapeHtml(text.zh)}</span>`;
}

function categoryFilters(scores) {
  const options = Object.entries({ '': { zh: '全部', en: 'All' }, ...scoreCategories });
  return options
    .map(([value, label]) => {
      if (value && !scores.some((score) => score.categories?.includes(value))) return '';
      return `<label>
      <input type="radio" name="category" value="${value}" ${value ? '' : 'checked'} />
      ${bilingual(label)}
    </label>`;
    })
    .join('\n');
}

function scoreCard({ slug, categories = [], title, subtitle, source, author, revision, render }) {
  const credits = [source, author].filter(Boolean).map(bilingual).join('<br>');
  const pageCount = render.manifest.pages.length;
  const pages = bilingual({
    en: pageCount === 1 ? '1 page' : `${pageCount} pages`,
    zh: `${pageCount} 页`,
  });
  return `<a class="score" data-categories="${categories.join(' ')}" href="./${slug}/" target="_blank" rel="noopener">
    <div class="score-sheet">
      <div class="preview">
        <img loading="lazy" src="/scores/${slug}/pages/1.svg?v=${encodeURIComponent(revision)}" alt="" />
      </div>
    </div>
    <div class="score-body">
      <div class="score-meta">
        ${subtitle ? `<p class="subtitle">${bilingual(subtitle)}</p>` : ''}
        <p class="score-pages">${pages}</p>
      </div>
      <h2>${bilingual(title)}</h2>
      ${credits ? `<p class="score-credits">${credits}</p>` : ''}
    </div>
  </a>`;
}

function singlePage(html, { slug, title }) {
  return html.replace(
    '<title>Ossia</title>',
    () => `
      <title data-zh="${escapeHtml(title.zh)} · Ossia">${escapeHtml(title.en)} · Ossia</title>
      <link rel="canonical" href="https://ossia.apporz.com/scores/${slug}/" />
      <meta property="og:title" content="${escapeHtml(title.en)} · Ossia" />
      <meta property="og:url" content="https://ossia.apporz.com/scores/${slug}/" />`,
  );
}

/** Emit one real HTML entry per score, so shared links need no SPA rewrite. */
export function scorePages() {
  let root;
  let snapshot;
  function collection() {
    if (!snapshot) {
      const scores = readScores(root);
      const audio = audioFiles(scores);
      const routes = new Map(scores.map((score) => [`/scores/${score.slug}/`, score]));
      snapshot = { scores, audio, routes };
    }
    return snapshot;
  }

  const types = { '.ogg': 'audio/ogg', '.mp3': 'audio/mpeg', '.json': 'application/json' };
  const viewer = fileURLToPath(new URL('./_viewer/index.html', import.meta.url));
  return {
    name: 'ossia-score-pages',
    enforce: 'post',
    configResolved(config) {
      root = join(config.publicDir, 'scores');
    },
    transformIndexHtml: {
      order: 'pre',
      handler(html) {
        const { scores } = collection();
        return html
          .replace(
            /<script src="(?:\.\.?\/)+assets\/language\.js"><\/script>/,
            () => `<script>${language}</script>`,
          )
          .replace(
            '<!-- score-list -->',
            () =>
              '<script type="application/json" id="score-list">' +
              JSON.stringify(
                scores.map(({ slug, title }) => ({ slug, title, href: '../' + slug + '/' })),
              ).replaceAll('<', '\\u003c') +
              '</script>',
          )
          .replace('<!-- categories -->', () => categoryFilters(scores))
          .replace('<!-- scores -->', () => scores.map(scoreCard).join('\n'));
      },
    },
    configureServer(server) {
      // A publish can replace a whole directory. Read the complete snapshot on
      // the next request, after the publisher finishes moving its files.
      server.watcher.add(root);
      server.watcher.on('all', (_, file) => {
        const path = resolve(file);
        if (path === root || path.startsWith(root + sep)) snapshot = undefined;
      });
      server.middlewares.use(async (request, response, next) => {
        if (!['GET', 'HEAD'].includes(request.method)) return next();
        const path = request.url.split('?')[0];
        if (!path.startsWith('/scores/') && !path.startsWith('/audio/')) return next();
        try {
          const { routes, audio } = collection();
          // Match a static host's directory redirects before resolving relative assets.
          if (routes.has(path + '/')) {
            response.writeHead(308, { Location: path + '/' + request.url.slice(path.length) });
            response.end();
            return;
          }
          const file = audio.get(path.slice(1));
          if (file) {
            response.setHeader('Content-Type', types[extname(path)] ?? 'text/plain');
            response.end(file);
            return;
          }
          const score = routes.get(path.replace(/index\.html$/, ''));
          if (!score) return next();
          const html = await server.transformIndexHtml(
            '/' + template,
            readFileSync(viewer, 'utf8'),
          );
          response.setHeader('Content-Type', 'text/html; charset=utf-8');
          response.end(singlePage(html, score));
        } catch (error) {
          next(error);
        }
      });
    },
    generateBundle(_, bundle) {
      const { routes, audio } = collection();
      for (const [fileName, source] of audio) {
        this.emitFile({ type: 'asset', fileName, source });
      }
      const html = bundle[template].source;
      delete bundle[template];
      for (const [path, score] of routes) {
        this.emitFile({
          type: 'asset',
          fileName: path.slice(1) + 'index.html',
          source: singlePage(html, score),
        });
      }
    },
  };
}
