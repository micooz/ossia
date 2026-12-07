import type { ServerResponse } from 'node:http';
import { fileURLToPath } from 'node:url';

import react from '@vitejs/plugin-react';
import { createLogger, defineConfig } from 'vite';
import type { Connect, Plugin } from 'vite';

import { createDevProxyLogging } from './dev-proxy.ts';

const devOrigin = 'http://127.0.0.1:5173';
const backendOrigin = 'http://127.0.0.1:3211';
const devProxyLogging = createDevProxyLogging(createLogger(), { devOrigin, backendOrigin });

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
    customLogger: devProxyLogging.logger,
    plugins: [react(), scoresRoute(), skillResources()],
    build: {
      target: 'es2022',
      outDir: mode === 'browser' ? 'dist-browser' : 'dist',
      sourcemap: false,
      rolldownOptions: { input },
    },
    server: {
      host: '127.0.0.1',
      port: 5173,
      strictPort: true,
      proxy: {
        '/api': {
          target: backendOrigin,
          changeOrigin: true,
          configure: devProxyLogging.configure,
        },
      },
    },
  };
});
