import { generateKeyPairSync, verify } from 'node:crypto';
import { readFileSync } from 'node:fs';

import { expect, test } from 'vite-plus/test';

import { compile, png, signed, timestamp } from '../../scripts/community/manifest.mjs';

const link = {
  id: 'site',
  title: { 'en-US': 'Site', 'zh-CN': '官网' },
  type: 'link',
  url: 'https://example.org',
  label: 'Site',
};
const directory = (...channels) => ({ schemaVersion: 1, revision: 1, channels });
test('community config compiles with all referenced images', () => {
  const source = JSON.parse(readFileSync('community/community.json'));
  expect(JSON.parse(compile(source)).revision).toBe(source.revision);
});
test('channel validation checks time, locale, identity and destinations', () => {
  const start = '2027-01-01T00:00:00+08:00';
  expect(timestamp(start)).toBe(Date.parse('2026-12-31T16:00Z'));
  expect(() => timestamp('2027-02-29T00:00:00Z')).toThrow();
  expect(() => compile(directory(link, link))).toThrow();
  for (const change of [
    { startsAt: start, expiresAt: start },
    { title: { 'en-US': 'Only' } },
    { url: 'file:///file' },
    { url: 'https://user@example.org' },
    { type: 'other' },
  ]) {
    expect(() => compile(directory({ ...link, ...change }))).toThrow();
  }
  expect(() =>
    compile(directory({ id: 'qr', title: link.title, type: 'qrcode', image: '../secret.png' })),
  ).toThrow();
  expect(() => png(Buffer.alloc(100))).toThrow();
});
test('community signing pins the key and covers the complete payload', () => {
  const { privateKey, publicKey } = generateKeyPairSync('ed25519');
  const pem = publicKey.export({ type: 'spki', format: 'pem' });
  const data = compile(directory(link));
  const { payload, signature } = JSON.parse(signed(data, privateKey, pem));
  expect(Buffer.from(payload, 'base64').toString()).toBe(data);
  expect(verify(null, Buffer.from(data), publicKey, Buffer.from(signature, 'base64'))).toBe(true);
  expect(verify(null, Buffer.from(data + ' '), publicKey, Buffer.from(signature, 'base64'))).toBe(
    false,
  );
  expect(() => signed(data, generateKeyPairSync('ed25519').privateKey, pem)).toThrow();
});

test('publisher and desktop use the same link contract', () => {
  const { base, valid, invalid } = JSON.parse(
    readFileSync('tests/fixtures/contracts/community.json'),
  );
  for (const patch of valid) expect(() => compile(directory({ ...base, ...patch }))).not.toThrow();
  for (const patch of invalid)
    expect(() => compile(directory({ ...base, ...patch })), JSON.stringify(patch)).toThrow();
});
test('links without an explicit label follow the URL and keep custom labels', () => {
  const { label, ...unlabelled } = link;
  const links = JSON.parse(
    compile(directory({ ...unlabelled, url: 'https://example.org/' }, { ...link, id: 'custom' })),
  ).channels;
  expect(links.map((c) => c.label)).toEqual(['https://example.org', label]);
});
