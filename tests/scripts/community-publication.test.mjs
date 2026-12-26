import { execFileSync } from 'node:child_process';
import { generateKeyPairSync } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { resolve, join } from 'node:path';

import { PNG } from 'pngjs';
import { expect, test } from 'vite-plus/test';

import { compile, png, signed, digest } from '../../scripts/community/manifest.mjs';

const link = {
  id: 'site',
  type: 'link',
  title: { 'en-US': 'Site', 'zh-CN': '官网' },
  url: 'https://example.org/',
  label: 'Site',
};
const config = (revision, channel = link) => ({ schemaVersion: 1, revision, channels: [channel] });
const mock = `globalThis.fetch=async (url,options)=>{
 const server=new URL(url).hostname==='ossia.apporz.com'?'OFFICIAL':'MIRROR';
 const envelope=process.env[server];
 if(envelope==='denied')return new Response(null,{status:403});
 if(envelope==='blocked'||!new Headers(options.headers).get('user-agent')?.startsWith('ossia-community/'))
   return new Response(null,{status:403,headers:{'cf-ray':'example-ray','cf-mitigated':'challenge'}});
 return envelope?new Response(envelope):new Response(null,{status:404});
}`;
function fixture({ onTestFinished }) {
  const cwd = mkdtempSync(join(tmpdir(), 'ossia-community-'));
  onTestFinished(() => rmSync(cwd, { recursive: true, force: true }));
  const git = (...args) => execFileSync('git', args, { cwd, stdio: 'pipe' });
  const file = (path) => join(cwd, path);
  git('init', '-q', '-b', 'main');
  git('remote', 'add', 'origin', cwd);
  for (const dir of ['community/images', 'scripts/community', '.github/workflows'])
    mkdirSync(file(dir), { recursive: true });

  writeFileSync(file('.github/workflows/pages.yml'), '');
  const { privateKey, publicKey } = generateKeyPairSync('ed25519');
  const pem = publicKey.export({ type: 'spki', format: 'pem' });
  writeFileSync(file('community/public.pem'), pem);
  function commit(data, withPublisher = true) {
    if (withPublisher) writeFileSync(file('scripts/community/publish.mjs'), '');
    writeFileSync(file('community/community.json'), JSON.stringify(data));
    git('add', 'community', 'scripts', '.github');
    git('-c', 'user.name=Test', '-c', 'user.email=test@example.org', 'commit', '-qm', 'fixture');
  }
  const envelope = (data) => signed(compile(data, file('community')), privateKey, pem);
  const build = (official = '', mirror = '', pages = '', action = 'build', sha = '') =>
    execFileSync(
      process.execPath,
      [
        '--import',
        'data:text/javascript,' + encodeURIComponent(mock),
        resolve('scripts/community/publish.mjs'),
        action,
      ],
      {
        cwd,
        stdio: 'pipe',
        env: {
          ...process.env,
          GITHUB_ACTIONS: 'true',
          PAGES_SHA: pages,
          COMMUNITY_SHA: sha,
          OFFICIAL: official,
          MIRROR: mirror,
          OSSIA_COMMUNITY_SIGNING_KEY: privateKey.export({ type: 'pkcs8', format: 'pem' }),
        },
      },
    );
  return { file, commit, envelope, build, head: () => git('rev-parse', 'HEAD').toString().trim() };
}

test('publication identifies itself and reports denied requests without treating them as missing', (ctx) => {
  const { commit, build } = fixture(ctx);
  commit(config(1));
  build();
  expect(() => build('blocked')).toThrow(/HTTP 403.*example-ray.*challenge/);
});

test(
  'only a challenged official request can use the verified Pages deployment',
  { timeout: 20000 },
  (ctx) => {
    const { commit, build, head, file, envelope } = fixture(ctx);
    commit(config(1));
    const previous = head();
    commit(config(2));
    build('blocked', '', previous);
    expect(() => build('denied', '', previous)).toThrow(/HTTP 403/);
    expect(() => build('', 'blocked', previous)).toThrow(/HTTP 403/);
    expect(() => build('blocked', '', 'a'.repeat(40))).toThrow(/Pages deployment/);
    expect(() => build('blocked', envelope(config(3)), previous)).toThrow(/revision/);
    const path = file('website/dist/community/community.json');
    const sha = digest(readFileSync(path));
    build('blocked', '', head(), 'stage', sha);
    writeFileSync(path, envelope(config(1)));
    expect(() => build('blocked', '', head(), 'stage', sha)).toThrow(/artifact/);
  },
);

test('revision one can launch after a higher draft but cannot replace a live revision', (ctx) => {
  const { commit, build, envelope } = fixture(ctx);
  commit(config(3), false);
  commit(config(1));
  build();
  expect(() => build(envelope(config(3)))).toThrow(/revision/i);
});

test('publication checks all prior revisions even when both sources are missing', (ctx) => {
  const { commit, build } = fixture(ctx);
  for (const revision of [10, 1, 2]) commit(config(revision));
  expect(() => build()).toThrow(/revision/i);
});
test(
  'publication verifies both sources and permits identical partial retries',
  { timeout: 20000 },
  (ctx) => {
    const { commit, build, envelope } = fixture(ctx);
    commit(config(10));
    const same = envelope(config(10));
    const old = envelope(config(9));
    const newer = envelope(config(11));
    expect(() => build(old, newer)).toThrow(/revision/i);
    expect(() => build(newer, old)).toThrow(/revision/i);
    expect(() => build(same, envelope(config(10, { ...link, label: 'Other' })))).toThrow(
      /revision/i,
    );
    expect(() => build(same, JSON.stringify({ ...JSON.parse(same), signature: 'wrong' }))).toThrow(
      /signature/i,
    );
    build(same, old);
    build(same, same);
  },
);
test('a clean Pages build retains the previous QR after replacement', (ctx) => {
  const { commit, build, file } = fixture(ctx);
  function invite(revision, expiresAt) {
    const bytes = PNG.sync.write(new PNG({ width: 24 + revision, height: 24, fill: true }));
    const image = png(bytes);
    writeFileSync(file('community/' + image), bytes);
    commit(config(revision, { type: 'qrcode', id: 'group', title: link.title, image, expiresAt }));
    return image;
  }
  const expired = invite(1, '2000-01-01T00:00:00Z');
  const previous = invite(2, new Date(Date.now() + 86400000).toISOString());
  const current = invite(3);
  build();
  const output = (path) => file('website/dist/community/' + path);
  expect(existsSync(output(expired))).toBe(false);
  for (const path of [previous, current]) expect(png(readFileSync(output(path)))).toBe(path);
  writeFileSync(file('community/' + previous), readFileSync(output(current)));
  expect(() => build()).toThrow(/Invalid image/);
});
test('URL changes also update address labels but preserve custom labels', (ctx) => {
  const { file, commit } = fixture(ctx);
  commit(config(1, { ...link, label: 'https://example.org' }));
  const update = () =>
    execFileSync(
      process.execPath,
      [resolve('scripts/community/cli.mjs'), 'update', 'site', '--url', 'https://new.example.org/'],
      { cwd: file('.') },
    );
  const label = () =>
    JSON.parse(compile(JSON.parse(readFileSync(file('community/community.json'))))).channels[0]
      .label;
  update();
  expect(label()).toBe('https://new.example.org');
  commit(config(3));
  update();
  expect(label()).toBe('Site');
});
