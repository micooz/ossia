import { readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

import react from '@vitejs/plugin-react';
import { parse, serialize } from 'parse5';

import { scorePages } from './scores/pages.mjs';

const root = fileURLToPath(new URL('.', import.meta.url));

function setupSkill() {
  const source = fileURLToPath(new URL('../skills/ossia-setup/SKILL.md', import.meta.url));
  return {
    name: 'ossia-setup-skill',
    configureServer(server) {
      server.middlewares.use((request, response, next) => {
        if (
          !['GET', 'HEAD'].includes(request.method) ||
          request.url.split('?')[0] !== '/SETUP.md'
        ) {
          return next();
        }
        response.setHeader('Content-Type', 'text/markdown; charset=utf-8');
        response.end(readFileSync(source));
      });
    },
    generateBundle() {
      this.addWatchFile(source);
      this.emitFile({ type: 'asset', fileName: 'SETUP.md', source: readFileSync(source) });
    },
  };
}

const pages = [
  'index.html',
  'cases/index.html',
  'scores/index.html',
  'download/index.html',
  'scores/_viewer/index.html',
];

function websiteHtml() {
  return {
    name: 'ossia-website-html',
    configureServer(server) {
      const directories = new Set(
        pages
          .filter((file) => file.endsWith('/index.html'))
          .map((file) => '/' + file.split('/')[0]),
      );
      server.middlewares.use((request, response, next) => {
        const path = request.url.split('?')[0];
        if (!directories.has(path) || !['GET', 'HEAD'].includes(request.method)) return next();
        response.writeHead(308, { Location: path + '/' + request.url.slice(path.length) });
        response.end();
      });
    },
    transformIndexHtml: {
      order: 'pre',
      handler(html, { filename }) {
        if (!html.includes('<!-- header -->')) return html;
        const file = relative(root, filename).replaceAll('\\', '/');
        const page = file === 'index.html' ? 'intro' : file.split('/')[0];
        const prefix = page === 'intro' ? './' : '../';
        return html
          .replace('<html lang="en">', '<html lang="en" data-page="' + page + '">')
          .replace(/<!-- (header|footer|setup|guide) -->/g, (_, name) => {
            const path = name === 'guide' ? 'download/guide.html' : 'partials/' + name + '.html';
            const content = readFileSync(join(root, path), 'utf8');
            if (name !== 'header') return content;
            return content
              .replace('data-nav="' + page + '"', 'aria-current="page"')
              .replaceAll('{{root}}', prefix);
          });
      },
    },
    enforce: 'post',
    generateBundle(_, bundle) {
      function visit(node) {
        // Social previews need the public URL of the final hashed image.
        if (node.tagName === 'meta' && node.attrs.some((attr) => attr.value === 'og:image')) {
          const image = node.attrs.find((attr) => attr.name === 'content');
          image.value = new URL(image.value, 'https://ossia.apporz.com/').href;
        }
        if (node.tagName === 'a' && node.attrs.some((attr) => attr.name === 'data-lightbox')) {
          const image = node.childNodes?.find((child) => child.tagName === 'img');
          const src = image?.attrs.find((attr) => attr.name === 'src')?.value;
          const href = node.attrs.find((attr) => attr.name === 'href');
          if (!src || !href) throw new Error('Lightbox link must contain an image and href');
          href.value = src;
        }
        for (const child of node.childNodes ?? []) visit(child);
      }
      for (const filename of pages) {
        const page = bundle[filename];
        if (!page || page.type !== 'asset') throw new Error('Missing built website ' + filename);
        const document = parse(String(page.source));
        visit(document);
        page.source = serialize(document);
      }
    },
  };
}

export default {
  root,
  appType: 'mpa',
  base: './',
  plugins: [react(), websiteHtml(), scorePages(), setupSkill()],
  build: {
    outDir: '../dist/website',
    emptyOutDir: true,
    assetsInlineLimit: 0,
    rolldownOptions: {
      input: pages.map((page) => join(root, page)),
      output: {
        codeSplitting: {
          groups: [
            { name: 'react', test: /[\\/]node_modules[\\/](?:react|react-dom|scheduler)[\\/]/ },
          ],
        },
        assetFileNames: 'assets/[name]-[hash:16][extname]',
        chunkFileNames: 'assets/[name]-[hash:16].js',
        entryFileNames: 'assets/[name]-[hash:16].js',
      },
    },
  },
};
