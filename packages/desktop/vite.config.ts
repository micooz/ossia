import fs from 'node:fs';
import type { ServerResponse } from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import react from '@vitejs/plugin-react';
import { createLogger, defineConfig } from 'vite';
import type { Connect, Plugin } from 'vite';

import { createDevProxyLogging } from './dev-proxy.ts';

const devOrigin = 'http://127.0.0.1:5173';
const backendOrigin = 'http://127.0.0.1:3211';
const devProxyLogging = createDevProxyLogging(createLogger(), { devOrigin, backendOrigin });

/** Keep downloadable recordings out of both the web payload and the embedded UI. */
function bundledResources(): Plugin {
  return {
    name: 'ossia-bundled-resources',
    apply: 'build',
    writeBundle(options) {
      if (!options.dir) throw new Error('UI build has no destination');
      const root = fileURLToPath(new URL('../../resources', import.meta.url));
      const audio = path.join(root, 'audio');
      const manifest = JSON.parse(fs.readFileSync(path.join(audio, 'manifest.json'), 'utf8'));
      const files = new Set<string>(['manifest.json', 'salamander/README']);
      for (const sample of manifest.instruments.piano.samples) {
        files.add(sample.ogg);
        files.add(sample.mp3);
      }
      fs.cpSync(audio, path.join(options.dir, 'audio'), {
        recursive: true,
        filter(file) {
          const relative = path.relative(audio, file).split(path.sep).join('/');
          return (
            !relative ||
            files.has(relative) ||
            [...files].some((name) => name.startsWith(relative + '/'))
          );
        },
      });
    },
  };
}

function skillResources(): Plugin {
  return {
    name: 'ossia-skill-resources',
    configureServer(server) {
      server.watcher.add(
        fileURLToPath(new URL('../ossia-backend/resources/skills', import.meta.url)),
      );
    },
  };
}

function scoresRoute(): Plugin {
  const pathname = (url: string | undefined) => {
    if (!url) return undefined;
    const query = url.indexOf('?');
    return query === -1 ? url : url.slice(0, query);
  };
  const rewrite = (url: string | undefined) => {
    const path = pathname(url);
    if (!url || !path) return undefined;
    const query = url.indexOf('?');
    return path === '/scores' ? `/scores.html${query === -1 ? '' : url.slice(query)}` : undefined;
  };
  const middleware = (
    req: Connect.IncomingMessage,
    res: ServerResponse,
    next: Connect.NextFunction,
  ) => {
    if (pathname(req.url) === '/score.html') {
      res.statusCode = 404;
      res.end('Not Found');
      return;
    }
    req.url = rewrite(req.url) ?? req.url;
    next();
  };
  return {
    name: 'ossia-scores-route',
    configureServer(server) {
      server.middlewares.use(middleware);
    },
    configurePreviewServer(server) {
      server.middlewares.use(middleware);
    },
  };
}

export default defineConfig(({ mode }) => {
  const input: Record<string, string> = { index: 'index.html', scores: 'scores.html' };
  if (mode !== 'browser') input.main = 'main.html';
  return {
    base: './',
    publicDir: mode === 'fixtures' ? '../../resources' : false,
    customLogger: devProxyLogging.logger,
    plugins: [bundledResources(), react(), scoresRoute(), skillResources()],
    build: {
      copyPublicDir: false,
      target: 'es2022',
      outDir: mode === 'browser' ? 'dist-browser' : 'dist',
      sourcemap: false,
      rolldownOptions: { input },
    },
    server: {
      host: '127.0.0.1',
      port: 5173,
      strictPort: true,
      // LAN score pages load Vite modules through the backend. Keep the rest of the
      // workspace outside Vite's file access scope.
      fs: {
        allow: [
          '.',
          '../ossia-score-viewer/src',
          ...(mode === 'fixtures' ? ['../../resources/audio'] : []),
          '../../node_modules',
          '../ossia-backend/resources/skills',
        ],
      },
      proxy: {
        ...(mode === 'fixtures'
          ? {}
          : { '/audio/': { target: backendOrigin, changeOrigin: true } }),
        '/api': {
          target: backendOrigin,
          changeOrigin: true,
          configure: devProxyLogging.configure,
        },
      },
    },
  };
});
