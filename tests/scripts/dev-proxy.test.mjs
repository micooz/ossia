import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';

import { test } from 'vite-plus/test';

import { createDevProxyLogging } from '../../packages/desktop/dev-proxy.ts';

test('reports a backend outage once and reports a new outage after recovery', () => {
  const warnings = [];
  const errors = [];
  const base = {
    warn: (message) => warnings.push(message),
    error: (...args) => errors.push(args),
  };
  const { logger, configure } = createDevProxyLogging(base, {
    devOrigin: 'http://127.0.0.1:5173',
    backendOrigin: 'http://127.0.0.1:3211',
  });
  const proxy = new EventEmitter();
  configure(proxy);
  const refused = Object.assign(new Error('connect ECONNREFUSED'), { code: 'ECONNREFUSED' });
  const options = { error: refused };

  logger.error('http proxy error: /api/v1/status', options);
  logger.error('http proxy error: /api/v1/documents/1/context', options);
  assert.equal(warnings.length, 1);
  assert.equal(errors.length, 0);

  const other = Object.assign(new Error('socket closed'), { code: 'ECONNRESET' });
  logger.error('http proxy error: /api/v1/status', { error: other });
  logger.error('unrelated error', options);
  assert.equal(errors.length, 2);

  proxy.emit('proxyRes');
  logger.error('http proxy error: /api/v1/status', options);
  assert.equal(warnings.length, 2);
});

test('rewrites only the Vite origin for requests forwarded to the backend', () => {
  const { configure } = createDevProxyLogging(
    { warn() {}, error() {} },
    {
      devOrigin: 'http://127.0.0.1:5173',
      backendOrigin: 'http://127.0.0.1:3211',
    },
  );
  const proxy = new EventEmitter();
  configure(proxy);
  const headers = {};
  const forwarded = { setHeader: (name, value) => (headers[name] = value) };
  proxy.emit('proxyReq', forwarded, { headers: { origin: 'http://127.0.0.1:5173' } });
  assert.equal(headers.origin, 'http://127.0.0.1:3211');
  delete headers.origin;
  proxy.emit('proxyReq', forwarded, { headers: { origin: 'https://untrusted.example' } });
  assert.equal(headers.origin, undefined);
  proxy.emit('proxyReq', forwarded, { headers: {} });
  assert.equal(headers.origin, undefined);
});
