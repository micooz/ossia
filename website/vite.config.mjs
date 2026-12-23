import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { parse, serialize } from 'parse5';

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

function websiteHtml() {
  return {
    name: 'ossia-website-html',
    enforce: 'post',
    transformIndexHtml: {
      order: 'pre',
      handler(html, context) {
        if (!context.bundle && !context.server) {
          const language = readFileSync(new URL('./assets/language.js', import.meta.url), 'utf8');
          return html.replace(
            '<script src="./assets/language.js"></script>',
            `<script>\n${language}\n</script>`,
          );
        }
        return html;
      },
    },
    generateBundle(_, bundle) {
      const score = 'assets/piano/paper-boats.ly';
      this.addWatchFile(join(root, score));
      this.emitFile({ type: 'asset', fileName: score, source: readFileSync(join(root, score)) });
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

const pages = ['index.html', 'piano.html', 'piano-zh.html'];

export default {
  root,
  base: './',
  plugins: [websiteHtml(), setupSkill()],
  build: {
    outDir: '../dist/website',
    emptyOutDir: true,
    assetsInlineLimit: 0,
    rolldownOptions: {
      input: pages.map((page) => join(root, page)),
      output: {
        assetFileNames: 'assets/[name]-[hash:16][extname]',
        chunkFileNames: 'assets/[name]-[hash:16].js',
        entryFileNames: 'assets/[name]-[hash:16].js',
      },
    },
  },
};
