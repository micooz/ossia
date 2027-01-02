import type { ScoreMarks, ScoreSettings } from '@ossia/viewer/protocol';
import { expect, test, type Page } from '@playwright/test';

import { element } from '../../ossia-score-viewer/tests/geometry-element.ts';
import { playback, system } from '../../ossia-score-viewer/tests/playback-data.ts';
import type { Entry, Opened, MarkView } from '../src/bridge.ts';

declare global {
  interface Window {
    practice: {
      now: number;
      state: AudioContextState | 'interrupted';
      clock?: OfflineAudioContext;
      starts: { when: number; offset: number }[];
      requests: string[];
      exports?: { action: string; pdf?: boolean; png?: string; id: string }[];
      exportFailed?: boolean;
      holdPage?: number;
      resumePage?: () => void;
      quality?: number;
      updates: number;
      syncs: number;
      rejectWrite?: boolean;
      changed?: boolean;
      rejectUpload?: boolean;
      connected?: boolean;
      release?: () => void;
      deferResume?: boolean;
      resume?: () => void;
    };
  }
}

async function library(
  page: Page,
  mode:
    | 'export'
    | 'multipage'
    | 'readable'
    | 'playable'
    | 'duet'
    | 'mismatch'
    | 'loading'
    | 'preparing'
    | 'updating'
    | 'marks'
    | 'conflict'
    | 'public',
) {
  const timeline = playback([system(1, 0, 2)]);
  if (mode === 'duet') {
    timeline.parts.push({ id: 'second', name: 'Piano', instrument: 'piano' });
    timeline.notes[1]!.partId = 'second';
    timeline.groups[1]!.partId = 'second';
  }
  timeline.beats = Array.from({ length: 4 }, (_, index) => ({
    index,
    startSeconds: index / 2,
    bpm: 120,
    count: 4,
    dotted: false,
    denominator: 4,
  }));
  await page.addInitScript(
    ({ mode, timeline, note }) => {
      const practice: Window['practice'] = {
        now: 0,
        state: 'running',
        starts: [],
        requests: [],
        updates: 0,
        syncs: 0,
      };
      window.practice = practice;
      // Keep the real Web Audio graph and scheduler, but never render sound.
      class Clock extends OfflineAudioContext {
        constructor() {
          super(1, 44100, 44100);
          practice.clock = this;
          Object.defineProperty(this, 'state', { get: () => practice.state });
        }
        get currentTime() {
          return practice.now;
        }
        async resume() {
          if (practice.deferResume)
            await new Promise<void>((resolve) => {
              practice.resume = resolve;
            });
          practice.state = 'running';
          this.dispatchEvent(new Event('statechange'));
        }
        async suspend() {
          practice.state = 'suspended';
        }
        async close() {
          practice.state = 'closed';
        }
        async decodeAudioData() {
          return this.createBuffer(1, 44100, 44100);
        }
        createBufferSource() {
          const source = super.createBufferSource();
          const start = source.start.bind(source);
          source.start = (when = 0, offset = 0) => {
            practice.starts.push({ when, offset });
            start(when, offset);
          };
          return source;
        }
      }
      Object.defineProperty(window, 'AudioContext', { value: Clock });
      const entries: Entry[] = ['First', 'Second'].map((name, i) => ({
        id: String(i + 1).repeat(64),
        title: { zh: name, en: name },
        markKey: ['marks', 'conflict', 'public', 'export'].includes(mode)
          ? String(i + 1).repeat(64)
          : undefined,
        kind: mode === 'public' ? 'public' : 'private',
        url:
          mode === 'public'
            ? 'https://ossia.apporz.com/zh/scores/demo/'
            : 'http://192.168.1.' + (i + 1) + ':3212/scores?documentId=demo',
        pages: 1,
        savedAt: 1,
        offline: {
          state: mode === 'readable' || mode === 'preparing' ? mode : 'playable',
          issues: [],
        },
      }));
      const renderKey = 'a'.repeat(64);
      const sourceHash = 'b'.repeat(64);
      let edition = 0;
      const editions = new Map<string, Entry>();
      const settings = new Map<string, ScoreSettings>();
      const downloaded = new Set<string>();
      const annotation = { id: 'a', text: '电脑版本', boxes: [], targets: [note.region.target] };
      const saved: MarkView = {
        generation: 0,
        marks: { annotations: mode === 'conflict' ? [annotation] : [], strokes: [] },
        pending: false,
        syncable: mode !== 'public',
        status: 'local',
        error: null,
        conflicts:
          mode === 'conflict'
            ? [{ kind: 'annotation', id: 'conflict', local: null, remote: annotation }]
            : [],
      };
      if (mode === 'export') {
        Object.defineProperty(crypto, 'randomUUID', { value: undefined });
        saved.marks = {
          annotations: [annotation],
          strokes: [{ page: 1, width: 0.025, color: 'red', points: [{ x: 0.5, y: 0.5 }] }],
        };
      }
      if (mode === 'export' || mode === 'multipage') {
        practice.exports = [];
      }
      Object.assign(window, {
        __TAURI_INTERNALS__: {
          transformCallback: () => 1,
          async invoke(
            name: string,
            args: {
              action: string;
              quality?: number;
              png?: string;
              edition: string;
              change: {
                instrument?: { partId: string; value: 'guitar' | 'violin' | null };
                reverb?: ScoreSettings['reverb'] | null;
              };
              id: string;
              edit: { marks: ScoreMarks; resolution?: { local: boolean } };
            },
          ) {
            if (name === 'quantize_page') {
              practice.quality = args.quality;
              return args.png;
            }
            if (name === 'plugin:ossia-native|share' && practice.exports) {
              if (
                args.action === 'page' &&
                practice.holdPage ===
                  practice.exports.filter((item) => item.action === 'page').length + 1
              )
                await new Promise<void>((resolve) => {
                  practice.resumePage = resolve;
                });
              practice.exports.push(args);
              if (args.action === 'page' && practice.exportFailed) throw new Error('storage');
              return { completed: true };
            }
            if (name === 'save_marks') {
              if (practice.rejectWrite) return Promise.reject('storage');
              if (args.edit.resolution) {
                saved.conflicts = [];
                if (args.edit.resolution.local) saved.marks.annotations = [];
              } else saved.marks = structuredClone(args.edit.marks);
              saved.pending = saved.syncable;
              saved.generation++;
              return structuredClone(saved);
            }
            if (name === 'sync_marks') {
              practice.syncs++;
              if (practice.changed) return Promise.reject('versionChanged');
              if (!practice.connected) return Promise.reject('unavailable');
              if (practice.rejectUpload) return { ...structuredClone(saved), error: 'rejected' };
              saved.pending = false;
              saved.generation++;
              return structuredClone(saved);
            }
            if (name === 'save_sound') {
              const id = editions.get(args.edition)!.id;
              const next: ScoreSettings = structuredClone(
                settings.get(id) ?? { revision: 0, instruments: {} },
              );
              const instrument = args.change.instrument;
              if (instrument) {
                if (instrument.value === 'violin') return Promise.reject('soundDisabled');
                if (instrument.value) {
                  next.instruments[instrument.partId] = instrument.value;
                  downloaded.add(id);
                } else delete next.instruments[instrument.partId];
              } else next.reverb = args.change.reverb ?? undefined;
              next.revision++;
              settings.set(id, next);
              return next;
            }
            if (name === 'close_score') return;
            if (name === 'first_page') return Promise.reject('corrupt');
            if (name === 'list_scores') return entries;
            if (name === 'prepare_score' && mode === 'readable') return entries[0]!.offline;
            if (name === 'prepare_score' && mode === 'preparing') {
              await new Promise<void>((resolve) => {
                practice.release = resolve;
              });
              return { state: 'playable', issues: [] };
            }
            const entry = entries.find((item) => item.id === args.id);
            if (name === 'refresh_score') {
              practice.updates++;
              if (practice.changed) return Promise.reject('noSpace');
              if (!entry || mode !== 'updating' || entry !== entries[0])
                return Promise.reject('unavailable');
              await new Promise<void>((resolve) => {
                practice.release = resolve;
              });
              entries[0] = { ...entry, savedAt: 2, title: { zh: 'New', en: 'New' } };
              return { entry: entries[0], updated: true };
            }
            if (name !== 'open_saved' || !entry) throw new Error('Unexpected command');
            editions.set(String(++edition), entry);
            return {
              entry,
              edition: String(edition),
              settings: settings.get(entry.id),
              marks: entry.markKey ? structuredClone(saved) : undefined,
              cached: false,
              render: {
                renderKey,
                manifest: {
                  sourceHash,
                  optionsHash: renderKey,
                  engineBuildId: 'test',
                  pages: Array.from({ length: mode === 'multipage' ? 3 : 1 }, (_, index) => ({
                    page: index + 1,
                    path: index + 1 + '.svg',
                    bytes: 10,
                    sha256: sourceHash,
                  })),
                  pdf: null,
                  midi: null,
                  diagnostics: [],
                  formatErrors: [],
                },
              },
            } satisfies Opened;
          },
        },
      });
      const fetch = window.fetch;
      window.fetch = async (url, init) => {
        const value = url instanceof Request ? url.url : String(url);
        if (!value.startsWith('score:')) return fetch(url, init);
        practice.requests.push(value);
        for (const [id, entry] of editions) {
          const base = 'score://localhost/' + id + '/';
          if (value === base + 'playback.json')
            return Response.json({
              ...timeline,
              renderKey,
              sourceHash: mode === 'mismatch' ? 'other' : sourceHash,
            });
          if (value === base + 'audio/manifest.json') {
            if (mode === 'loading')
              await new Promise<void>((resolve) => {
                practice.release = resolve;
              });
            return Response.json({
              instruments: {
                guitar: downloaded.has(entry.id)
                  ? {
                      samples: [
                        { name: 'guitar', pitch: 60, mp3: 'guitar.mp3', ogg: 'guitar.mp3' },
                      ],
                    }
                  : undefined,
                piano: {
                  samples: [{ name: 'sample', pitch: 60, ogg: 'sample.ogg', mp3: 'sample.mp3' }],
                },
              },
            });
          }
          if (
            value === base + 'audio/guitar.mp3' ||
            value === base + 'audio/sample.ogg' ||
            value === base + 'audio/sample.mp3'
          )
            return new Response(new Uint8Array(1));
          if (value === base + 'geometry.json')
            return Response.json({
              renderKey,
              sourceHash,
              pages: [
                {
                  page: 1,
                  capability: entry.markKey ? 'measure' : 'none',
                  elements: entry.markKey ? [note] : [],
                  regions: [],
                  viewBox: entry.markKey ? { x0: 0, y0: 0, x1: 210, y1: 297 } : null,
                },
              ],
            });
          if (
            value === base + '1.svg' ||
            (mode === 'multipage' && [base + '2.svg', base + '3.svg'].includes(value))
          )
            return new Response(
              '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 210 297"><text x="10" y="15">' +
                entry.title.zh +
                '</text><script>throw new Error()</script></svg>',
            );
        }
        throw new Error('Unexpected local resource ' + value);
      };
    },
    { mode, timeline, note: element('note', 'note-head', 100, 60) },
  );
  await page.goto('/');
  await expect(page.getByRole('listitem')).toHaveCount(2);
  await page.context().setOffline(true);
}

test('switching offline from the title opens the selected pages and restores zoom per score', async ({
  page,
}) => {
  await library(page, 'readable');
  await page.getByRole('button', { name: /First/ }).tap();
  const zoom = page.locator('.score-zoom-trigger');
  await expect(page.locator('.score-drawing svg text')).toHaveText('First');
  const initial = await zoom.innerText();
  await page.getByRole('button', { name: '放大', exact: true }).tap();
  await expect(zoom).not.toHaveText(initial);
  const changed = await zoom.innerText();
  for (const name of ['Second', 'First']) {
    await page.getByRole('heading').getByRole('button').tap();
    await page.getByRole('menuitemradio', { name: new RegExp(name) }).tap();
    await expect(page.locator('.score-drawing svg text')).toHaveText(name);
    await expect(zoom).toHaveText(name === 'First' ? changed : initial);
  }
});

test('offline reading scopes geometry and drawings to the selected source', async ({ page }) => {
  await library(page, 'readable');
  for (const name of ['First', 'Second', 'First']) {
    await page.getByRole('button', { name: new RegExp(name) }).click();
    await expect(page.locator('.score-drawing svg text')).toHaveText(name);
    await expect(page.locator('.score-drawing script')).toHaveCount(0);
    await expect(page.getByRole('alert')).toHaveCount(0);
    await expect(page.locator('.score-playback-toggle')).toHaveAttribute('aria-disabled', 'true');
    await page.getByRole('button', { name: '乐谱', exact: true }).click();
  }
  expect(
    await page.evaluate(() =>
      window.practice.requests.some((url) => url.includes('playback.json')),
    ),
  ).toBe(false);
});

test('preparation enables practice without remounting the page or resetting zoom', async ({
  page,
}) => {
  await library(page, 'preparing');
  await page.getByRole('button', { name: /First/ }).tap();
  const play = page.locator('.score-playback-toggle');
  const zoom = page.locator('.score-zoom-trigger');
  await expect(play).toHaveAttribute('aria-disabled', 'true');
  await expect(page.locator('.score-drawing svg text')).toHaveText('First');
  await page.getByRole('button', { name: '放大', exact: true }).tap();
  const level = await zoom.innerText();
  const canvas = await page.locator('.score-scroll').elementHandle();
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  expect(await page.evaluate(() => window.practice.updates)).toBe(0);
  await page.evaluate(() => window.practice.release!());
  await expect(play).toHaveAttribute('aria-disabled', 'false');
  await expect(zoom).toHaveText(level);
  expect(await canvas!.evaluate((element) => element.isConnected)).toBe(true);
  await page.locator('.score-fullscreen-toggle').tap();
  await expect(page.locator('.mobile-reader header')).toHaveCount(0);
  const tools = page.locator('.score-feature-toolbar.is-floating');
  await expect(tools).toBeVisible();
  const bounds = await tools.boundingBox();
  expect(bounds!.y + bounds!.height).toBeLessThanOrEqual(
    (await page.locator('.score-scroll').boundingBox())!.y,
  );
  await page.locator('.score-fullscreen-toggle').tap();
  await expect(page.locator('.mobile-reader header')).toBeVisible();
  await expect(page.locator('.mobile-reader a, .score-annotation-toggle')).toHaveCount(0);
});

test('backgrounding and an interrupted clock require one explicit play from the saved position', async ({
  page,
}) => {
  await library(page, 'playable');
  await page.getByRole('button', { name: /First/ }).tap();
  const play = page.locator('.score-playback-toggle');
  const tempo = page.locator('.tempo-trigger');
  await expect(play).toHaveAttribute('aria-disabled', 'false');
  await tempo.tap();
  await page.getByRole('button', { name: '75%' }).tap();
  await page.getByRole('button', { name: '开始', exact: true }).tap();
  await page.keyboard.press('Escape');
  await expect(tempo).toHaveAttribute('data-clicking', 'true');
  await play.tap();
  await expect(play).toHaveAttribute('aria-pressed', 'true');
  await expect.poll(() => page.evaluate(() => window.practice.starts.length)).toBe(1);

  await page.evaluate(() => {
    window.practice.now = window.practice.starts[0]!.when + 0.4;
    Object.defineProperty(document, 'hidden', { configurable: true, value: true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await expect(play).toHaveAttribute('aria-pressed', 'false');
  await expect(tempo).toHaveAttribute('data-clicking', 'false');
  await page.evaluate(() => {
    // Simulate iOS advancing the audio clock while the WebView is suspended.
    window.practice.now = 5;
    window.practice.state = 'running';
    Object.defineProperty(document, 'hidden', { configurable: true, value: false });
    document.dispatchEvent(new Event('visibilitychange'));
    window.practice.clock!.dispatchEvent(new Event('statechange'));
  });
  await expect(play).toHaveAttribute('aria-pressed', 'false');
  expect(await page.evaluate(() => window.practice.starts.length)).toBe(1);
  await play.tap();
  await expect
    .poll(() => page.evaluate(() => window.practice.starts[1]?.offset))
    .toBeCloseTo(0.4, 5);

  await page.evaluate(() => {
    window.practice.now = window.practice.starts[1]!.when + 0.2;
    window.practice.state = 'interrupted';
    window.practice.deferResume = true;
    window.practice.clock!.dispatchEvent(new Event('statechange'));
  });
  await expect(play).toHaveAttribute('aria-pressed', 'false');
  await play.tap();
  await expect.poll(() => page.evaluate(() => !!window.practice.resume)).toBe(true);
  await page.evaluate(() => window.practice.resume!());
  await expect
    .poll(() => page.evaluate(() => window.practice.starts[2]?.offset))
    .toBeCloseTo(0.6, 5);
  await play.tap();
  await page.evaluate(() => window.dispatchEvent(new Event('pagehide')));
  await expect(play).toHaveAttribute('aria-pressed', 'false');
  expect(await page.evaluate(() => window.practice.starts.length)).toBe(3);
  await page.getByRole('button', { name: '乐谱', exact: true }).tap();
  await expect.poll(() => page.evaluate(() => window.practice.state)).toBe('closed');
  await page.getByRole('button', { name: /First/ }).tap();
  await expect(tempo).toBeEnabled();
  await tempo.tap();
  await expect(page.getByRole('button', { name: '75%' })).toHaveAttribute('aria-pressed', 'true');
  expect(
    await page.evaluate(
      () => window.practice.requests.filter((url) => url.endsWith('/playback.json')).length,
    ),
  ).toBe(2);
});

test('interrupting sample loading prevents a delayed start without losing the score', async ({
  page,
}) => {
  await library(page, 'loading');
  await page.getByRole('button', { name: /First/ }).tap();
  const play = page.locator('.score-playback-toggle');
  await expect(play).toHaveAttribute('aria-disabled', 'false');
  await play.tap();
  await expect.poll(() => page.evaluate(() => !!window.practice.release)).toBe(true);
  await page.evaluate(() => {
    window.dispatchEvent(new Event('pagehide'));
    window.practice.release!();
  });
  await expect(play).toHaveAttribute('aria-disabled', 'false');
  await expect(play).toHaveAttribute('aria-pressed', 'false');
  expect(await page.evaluate(() => window.practice.starts)).toEqual([]);
  await play.tap();
  await expect.poll(() => page.evaluate(() => window.practice.starts.length)).toBe(1);
  await expect(play).toHaveAttribute('aria-pressed', 'true');
});

test('a metronome started from pause may await the clock before interruption tracking', async ({
  page,
}) => {
  await library(page, 'playable');
  await page.getByRole('button', { name: /First/ }).tap();
  const play = page.locator('.score-playback-toggle');
  const tempo = page.locator('.tempo-trigger');
  await expect(play).toHaveAttribute('aria-disabled', 'false');
  await play.tap();
  await expect(play).toHaveAttribute('aria-pressed', 'true');
  await play.tap();
  await expect.poll(() => page.evaluate(() => window.practice.state)).toBe('suspended');
  await page.evaluate(() => {
    window.practice.deferResume = true;
  });
  await tempo.tap();
  await page.getByRole('button', { name: '开始', exact: true }).tap();
  await expect.poll(() => page.evaluate(() => !!window.practice.resume)).toBe(true);
  await expect(tempo).toHaveAttribute('data-clicking', 'true', { timeout: 1000 });
  await page.evaluate(() => window.practice.resume!());
  await expect.poll(() => page.evaluate(() => window.practice.state)).toBe('running');
  await expect(tempo).toHaveAttribute('data-clicking', 'true');
  await page.evaluate(() => {
    window.practice.state = 'suspended';
    window.practice.clock!.dispatchEvent(new Event('statechange'));
  });
  await expect(tempo).toHaveAttribute('data-clicking', 'false');
});

test('a timeline from another source is rejected while pages remain readable', async ({ page }) => {
  await library(page, 'mismatch');
  await page.getByRole('button', { name: /First/ }).tap();
  await expect(page.getByRole('alert')).toContainText('无法读取');
  await expect(page.locator('.score-drawing svg text')).toHaveText('First');
  await expect(page.locator('.score-playback-toggle')).toHaveAttribute('aria-disabled', 'true');
  expect(
    await page.evaluate(() => window.practice.requests.some((url) => url.includes('/audio/'))),
  ).toBe(false);
});

test('an update arriving during playback leaves the active score and transport untouched', async ({
  page,
}) => {
  await library(page, 'updating');
  await page.getByRole('button', { name: /First/ }).tap();
  const play = page.locator('.score-playback-toggle');
  await expect(play).toHaveAttribute('aria-disabled', 'false');
  await play.tap();
  await expect(play).toHaveAttribute('aria-pressed', 'true');
  const canvas = await page.locator('.score-scroll').elementHandle();
  const box = await canvas!.boundingBox();
  await page.evaluate(() => {
    window.dispatchEvent(new Event('online'));
    window.practice.release!();
  });
  await expect(page.locator('.offline-status')).toContainText('新版已就绪');
  await expect(page.locator('.score-drawing svg text')).toHaveText('First');
  await expect(play).toHaveAttribute('aria-pressed', 'true');
  expect(await canvas!.boundingBox()).toEqual(box);
  expect(await page.evaluate(() => window.practice.updates)).toBe(1);
  await page.getByRole('button', { name: '乐谱', exact: true }).tap();
  await expect(page.getByRole('listitem').first()).toContainText('New');
});

test('late updates only change the library after switching scores', async ({ page }) => {
  await library(page, 'updating');
  await page.getByRole('button', { name: /First/ }).tap();
  await expect.poll(() => page.evaluate(() => !!window.practice.release)).toBe(true);
  await page.getByRole('button', { name: '乐谱', exact: true }).tap();
  await page.getByRole('button', { name: /Second/ }).tap();
  await page.evaluate(() => window.practice.release!());
  await expect(page.locator('.score-drawing svg text')).toHaveText('Second');
  await expect(page.locator('.offline-status')).not.toContainText('新版已就绪');
  await page.getByRole('button', { name: '乐谱', exact: true }).tap();
  await expect(page.getByRole('listitem').first()).toContainText('New');
});

test('offline note and ink survive reopening and sync on reconnect without remounting playback', async ({
  page,
}) => {
  await library(page, 'marks');
  const open = () => page.getByRole('button', { name: /First/ }).tap();
  await open();
  await page.getByRole('button', { name: '打开标注' }).tap();
  const overlay = page.locator('.overlay.interactive').first();
  const point = await overlay.evaluate((svg: SVGSVGElement) => {
    const { x, y } = new DOMPoint(101, 61).matrixTransform(svg.getScreenCTM()!);
    return { x, y };
  });
  await page.touchscreen.tap(point.x, point.y);
  await page.getByRole('textbox', { name: '标注' }).fill('轻一些');
  await page.getByRole('button', { name: '提交标注' }).tap();
  await expect(page.getByText('标记待同步')).toBeVisible();
  await page.getByRole('button', { name: '画笔', exact: true }).tap();
  await page.touchscreen.tap(point.x, point.y + 100);
  await expect(page.locator('.score-freehand-layer circle')).toHaveCount(1);
  await page.getByRole('button', { name: '乐谱', exact: true }).tap();
  await open();
  await expect(page.locator('.score-freehand-layer circle')).toHaveCount(1);
  await expect(page.getByText('已添加 1 个标注')).toBeVisible();
  const badge = await page.locator('.score-annotation-badge').boundingBox();
  const controls = await page.locator('.score-controls').boundingBox();
  expect(badge!.y + badge!.height).toBeLessThan(controls!.y);
  const play = page.locator('.score-playback-toggle');
  await play.tap();
  await expect(play).toHaveAttribute('aria-pressed', 'true');
  await page.evaluate(() => {
    window.practice.connected = true;
    window.dispatchEvent(new Event('online'));
  });
  await expect(page.locator('.mark-status')).toBeHidden();
  await expect(play).toHaveAttribute('aria-pressed', 'true');
});

test('a refused upload stays editable and can be corrected', async ({ page }) => {
  await library(page, 'marks');
  await page.getByRole('button', { name: /First/ }).tap();
  await page.evaluate(() => {
    window.practice.connected = true;
    window.practice.rejectUpload = true;
  });
  await page.getByRole('button', { name: '画笔', exact: true }).tap();
  await page.locator('.page-host').first().tap();
  await expect(page.getByText(/修改内容后会自动同步/)).toBeVisible();
  await expect(page.locator('.score-freehand-layer circle')).toHaveCount(1);
  await page.evaluate(() => {
    window.practice.rejectUpload = false;
  });
  await page.locator('.page-host').first().tap();
  await expect(page.locator('.mark-status')).toBeHidden();
  await expect(page.locator('.score-freehand-layer circle')).toHaveCount(2);
});

test('conflict review can defer or apply the local deletion', async ({ page }) => {
  await library(page, 'conflict');
  await page.getByRole('button', { name: /First/ }).tap();
  const review = page.getByRole('button', { name: /查看冲突/ });
  await review.tap();
  await expect(page.getByText('电脑版本', { exact: true })).toBeVisible();
  await expect(page.getByText('已删除')).toBeVisible();
  await page.getByRole('button', { name: '稍后处理' }).tap();
  await review.tap();
  await page.getByRole('button', { name: '采用此设备的删除操作' }).tap();
  await expect(review).toHaveCount(0);
  await expect(page.getByText('标记待同步')).toBeVisible();
  await expect(page.locator('.score-annotation-badge')).toHaveCount(0);
});

test('public ink is local and a failed write stays editable until retry succeeds', async ({
  page,
}) => {
  await library(page, 'public');
  await page.getByRole('button', { name: /First/ }).tap();
  await page.evaluate(() => {
    window.practice.rejectWrite = true;
  });
  await page.getByRole('button', { name: '画笔', exact: true }).tap();
  await page.locator('.page-host').first().tap();
  await expect(page.getByText(/标记未保存/)).toBeVisible();
  await expect(page.getByRole('button', { name: '乐谱', exact: true })).toBeDisabled();
  await expect(page.getByRole('heading').getByRole('button')).toHaveCount(0);
  await page.evaluate(() => {
    window.practice.rejectWrite = false;
    window.dispatchEvent(new Event('online'));
  });
  await expect(page.getByRole('button', { name: '重试保存' })).toHaveCount(0);
  await expect(page.locator('.mark-status')).toBeHidden();
  await expect(page.getByRole('heading').getByRole('button')).toBeEnabled();
  await expect(page.locator('.score-freehand-layer circle')).toHaveCount(1);
  expect(await page.evaluate(() => window.practice.syncs)).toBe(0);
});

test('version and storage failures appear above the page without manual actions', async ({
  page,
}) => {
  await library(page, 'marks');
  await page.evaluate(() => {
    window.practice.changed = true;
  });
  await page.getByRole('button', { name: /First/ }).tap();
  const status = page.locator('.offline-status');
  await expect(status).toContainText('存储空间不足');
  await expect(status).toContainText('乐谱版本已变化');
  await expect(status.getByRole('button')).toHaveCount(0);
  const box = (await status.boundingBox())!;
  expect(box.y + box.height).toBeLessThanOrEqual(
    (await page.locator('.score-scroll').boundingBox())!.y,
  );
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect.poll(() => page.evaluate(() => window.practice.updates)).toBe(2);
  expect(await page.evaluate(() => window.practice.syncs)).toBe(2);
});

test('offline marks sync automatically on reconnect', async ({ page }) => {
  await library(page, 'marks');
  await page.getByRole('button', { name: /First/ }).tap();
  const status = page.locator('.offline-status');
  await expect(status.getByRole('button', { name: '检查更新' })).toHaveCount(0);
  await expect(status).toBeHidden();
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect.poll(() => page.evaluate(() => window.practice.syncs)).toBe(2);
  expect(await page.evaluate(() => window.practice.updates)).toBe(2);
});

test('hide and restore reading controls across scores without hiding practice tools', async ({
  page,
}) => {
  await library(page, 'readable');
  const settings = page.getByRole('button', { name: '乐谱设置', exact: true });
  const toggle = page.getByRole('switch', { name: '显示右下角控件' });
  const controls = page.locator('.score-controls');
  await page.getByRole('button', { name: /First/ }).tap();
  await expect(controls).toBeVisible();
  await settings.tap();
  await toggle.tap();
  await expect(toggle).not.toBeChecked();
  await page.keyboard.press('Escape');
  await expect(controls).toHaveCount(0);
  await expect(page.locator('.score-feature-toolbar')).toBeVisible();
  await page.getByRole('button', { name: '乐谱', exact: true }).tap();
  await page.getByRole('button', { name: /Second/ }).tap();
  await expect(page.locator('.score-drawing svg text')).toHaveText('Second');
  await expect(controls).toHaveCount(0);
  await settings.tap();
  await expect(toggle).not.toBeChecked();
  await toggle.tap();
  await expect(controls).toBeVisible();
});

test('instrument and reverb changes persist locally and a rejected sound keeps the earlier bank', async ({
  page,
}) => {
  await library(page, 'playable');
  const first = page.getByRole('button', { name: /First/ });
  await first.tap();
  const play = page.locator('.score-playback-toggle');
  await expect(play).toHaveAttribute('aria-disabled', 'false');
  await play.tap();
  await expect(play).toHaveAttribute('aria-pressed', 'true');
  await play.tap();
  const gear = page.getByRole('button', { name: '乐谱设置', exact: true });
  await gear.tap();
  const sound = page.getByRole('combobox', { name: '音色' });
  const reverb = page.getByRole('combobox', { name: '混响' });
  await sound.selectOption('guitar');
  await expect(sound).toHaveValue('guitar');
  await reverb.selectOption('practiceRoom');
  await expect(reverb).toHaveValue('practiceRoom');
  await sound.selectOption('violin');
  await expect(page.getByRole('alert')).toContainText('启用该音色');
  await expect(sound).toHaveValue('guitar');
  await page.keyboard.press('Escape');
  await play.tap();
  await expect(play).toHaveAttribute('aria-pressed', 'true');
  await expect
    .poll(() =>
      page.evaluate(() => window.practice.requests.some((url) => url.endsWith('/guitar.mp3'))),
    )
    .toBe(true);
  await page.getByRole('button', { name: '乐谱', exact: true }).tap();
  await first.tap();
  await gear.tap();
  await expect(sound).toHaveValue('guitar');
  await expect(reverb).toHaveValue('practiceRoom');
  await reverb.selectOption('off');
  await sound.selectOption('auto');
  await expect(sound).toHaveValue('auto');
  await expect(reverb).toHaveValue('off');
});

test('share selected pages offline with actual progress and desktop drawing controls', async ({
  page,
}) => {
  await library(page, 'multipage');
  await page.getByRole('button', { name: /First/ }).tap();
  await page.getByRole('button', { name: '分享', exact: true }).tap();
  const dialog = page.getByRole('dialog', { name: '分享乐谱' });
  await expect(dialog.getByRole('checkbox', { name: '包含绘图' })).toBeChecked();
  await dialog.getByLabel(/分享指定页面/).click();
  await expect(dialog.getByLabel('结束页')).toHaveValue('3');
  const share = dialog.getByRole('button', { name: '分享', exact: true });
  await dialog.getByLabel('起始页').fill('4');
  await expect(share).toBeDisabled();
  await dialog.getByLabel('起始页').fill('2');
  await page.setViewportSize({ width: 568, height: 320 });
  await expect(share).toBeInViewport({ ratio: 1 });
  await page.evaluate(() => {
    window.practice.holdPage = 2;
  });
  await share.tap();
  const progress = dialog.getByRole('progressbar', { name: '生成页面' });
  await expect(progress).toHaveAttribute('value', '1');
  await expect(progress).toHaveAttribute('max', '2');
  await expect(dialog.getByText('1 / 2', { exact: true })).toBeVisible();
  await expect(dialog.getByRole('button', { name: '分享中…' })).toBeDisabled();
  await expect(dialog.getByRole('button', { name: '取消' })).toBeInViewport();
  const footer = dialog.locator('.export-dialog-footer');
  await expect(footer.getByRole('button')).toHaveCount(1);
  for (const width of [390, 1180]) {
    await page.setViewportSize({ width, height: 820 });
    const bar = (await progress.boundingBox())!;
    const action = (await footer.getByRole('button').boundingBox())!;
    expect(action.x - bar.x - bar.width).toBeGreaterThan(0);
    expect(action.x - bar.x - bar.width).toBeLessThanOrEqual(18);
    expect(bar.y).toBeLessThan(action.y + action.height);
  }
  await page.waitForFunction(() => !!window.practice.resumePage);
  await page.evaluate(() => window.practice.resumePage!());
  await expect(dialog).toBeHidden();
  expect(await page.evaluate(() => window.practice.exports!.map((item) => item.action))).toEqual([
    'start',
    'page',
    'page',
    'present',
  ]);
});

test('cancelling a page in progress clears the shared status and skips presentation', async ({
  page,
}) => {
  await library(page, 'multipage');
  await page.getByRole('button', { name: /First/ }).tap();
  await page.getByRole('button', { name: '分享', exact: true }).tap();
  const dialog = page.getByRole('dialog', { name: '分享乐谱' });
  await page.evaluate(() => {
    window.practice.holdPage = 1;
  });
  await dialog.getByRole('button', { name: '分享', exact: true }).tap();
  await page.waitForFunction(() => !!window.practice.resumePage);
  await expect(dialog.getByRole('progressbar')).toHaveAttribute('value', '0');
  await dialog.getByRole('button', { name: '取消' }).tap();
  await page.evaluate(() => window.practice.resumePage!());
  await expect(dialog.getByRole('progressbar')).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: '分享', exact: true })).toBeEnabled();
  expect(await page.evaluate(() => window.practice.exports!.map((item) => item.action))).toEqual([
    'start',
    'page',
    'cancel',
  ]);
});

test('offline export shares numbered annotation text and optional ink, clears failed jobs and retries', async ({
  page,
}) => {
  await library(page, 'export');
  await page.getByRole('button', { name: /First/ }).click();
  const open = page.locator('.topbar-export');
  await open.click();
  const dialog = page.getByRole('dialog', { name: '分享乐谱' });
  await expect(dialog.getByLabel('文件名')).toBeVisible();
  await expect(dialog.locator('.export-format')).toHaveCount(2);
  await expect(dialog.getByLabel('分享指定页面')).not.toBeChecked();
  await expect(dialog.getByRole('button', { name: /^PDF/ })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect(dialog.locator('.export-preview-page img')).toBeVisible();
  const share = dialog.getByRole('button', { name: '分享', exact: true });
  const password = dialog.getByLabel('PDF 密码', { exact: true });
  await password.fill('测试');
  await expect(share).toBeDisabled();
  await password.fill('test-314');
  await share.click();
  await expect(dialog).toBeHidden();
  expect(await page.evaluate(() => window.practice.exports![0])).toMatchObject({
    password: 'test-314',
  });
  const actions = () => page.evaluate(() => window.practice.exports!.map(({ action }) => action));
  expect(await actions()).toEqual(['start', 'page', 'page', 'present']);
  expect(await page.evaluate(() => window.practice.exports![0]!.pdf)).toBe(true);
  async function pageColor(index: number) {
    return page.evaluate(async (i) => {
      const image = new Image();
      image.src = 'data:image/png;base64,' + window.practice.exports!.at(i)!.png;
      await image.decode();
      const ctx = document.createElement('canvas').getContext('2d')!;
      ctx.drawImage(image, -Math.floor(image.width / 2), -Math.floor(image.height / 2));
      return Array.from(ctx.getImageData(0, 0, 1, 1).data);
    }, index);
  }
  expect(await pageColor(1)).toEqual([255, 59, 48, 255]);
  await open.click();
  await expect(password).toHaveValue('');
  await dialog.getByRole('button', { name: /^PNG/ }).click();
  await expect(dialog.getByText('图片质量 90%')).toBeVisible();
  await expect(dialog.getByLabel('像素宽度')).toBeVisible();
  await expect(dialog.getByLabel('文件名')).toHaveValue('First');
  await dialog.getByLabel('文件名').fill('练习');
  await dialog.getByLabel('像素宽度').fill('840');
  await dialog.getByLabel('透明背景').click();
  await dialog.getByRole('checkbox', { name: /包含绘图/ }).click();
  await dialog.getByRole('checkbox', { name: /包含标注/ }).click();
  await page.evaluate(() => {
    window.practice.exportFailed = true;
  });
  await share.click();
  await expect(dialog.getByRole('alert')).toBeVisible();
  expect((await actions()).slice(-3)).toEqual(['start', 'page', 'cancel']);
  expect(await page.evaluate(() => window.practice.quality)).toBe(90);
  await expect(dialog.getByRole('progressbar')).toHaveCount(0);
  await dialog.getByRole('slider', { name: '图片质量' }).press('End');
  await page.evaluate(() => {
    window.practice.quality = undefined;
  });
  await page.evaluate(() => {
    window.practice.exportFailed = false;
  });
  await share.click();
  await expect(dialog).toBeHidden();
  expect((await actions()).slice(-3)).toEqual(['start', 'page', 'present']);
  expect(await page.evaluate(() => window.practice.exports!.at(-3)!.pdf)).toBe(false);
  expect(await pageColor(-2)).toEqual([0, 0, 0, 0]);
  expect(
    await page.evaluate(async () => {
      const image = new Image();
      image.src = 'data:image/png;base64,' + window.practice.exports!.at(-2)!.png;
      await image.decode();
      return image.naturalWidth;
    }),
  ).toBe(840);
  expect(await page.evaluate(() => window.practice.exports!.at(-3))).toMatchObject({
    title: '练习',
  });
  expect(await page.evaluate(() => window.practice.quality)).toBeUndefined();
  await open.click();
  await expect(dialog.getByText('图片质量 100%')).toBeVisible();
  await expect(dialog.getByLabel('文件名')).toHaveValue('练习');
  await expect(dialog.getByLabel('像素宽度')).toHaveValue('840');
  await expect(dialog.getByLabel('透明背景')).toBeChecked();
  await expect(dialog.getByLabel('包含绘图')).not.toBeChecked();
  await expect(dialog.getByLabel(/包含标注/)).not.toBeChecked();
});

test('identically named parts have independent instrument settings', async ({ page }) => {
  await library(page, 'duet');
  const first = page.getByRole('button', { name: /First/ });
  const gear = page.getByRole('button', { name: '乐谱设置', exact: true });
  const upper = page.getByRole('combobox', { name: '钢琴 1' });
  const lower = page.getByRole('combobox', { name: '钢琴 2' });
  await first.tap();
  await gear.tap();
  await lower.selectOption('guitar');
  await expect(upper).toHaveValue('auto');
  await expect(lower).toHaveValue('guitar');
  await upper.selectOption('piano');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '乐谱', exact: true }).tap();
  await first.tap();
  await gear.tap();
  await expect(upper).toHaveValue('piano');
  await expect(lower).toHaveValue('guitar');
  await upper.selectOption('auto');
  await expect(lower).toHaveValue('guitar');
});

test('the shared score bar keeps title, practice tools and actions accessible after rotation', async ({
  page,
}) => {
  await library(page, 'marks');
  await page.getByRole('button', { name: /First/ }).tap();
  const bar = page.locator('.score-topbar');
  const title = bar.getByRole('button', { name: /First/ });
  const play = bar.locator('.score-playback-toggle');
  const download = bar.getByRole('button', { name: '分享', exact: true });
  const gear = bar.getByRole('button', { name: '乐谱设置', exact: true });
  for (const [width, height] of [
    [320, 568],
    [390, 844],
    [844, 390],
    [1180, 820],
  ] as const) {
    await page.setViewportSize({ width, height });
    for (const target of [title, play, download, gear]) {
      await expect(target).toBeInViewport({ ratio: 1 });
    }
    const left = (await title.boundingBox())!;
    const first = (await title
      .locator(width > 800 ? '.score-title-menu-icon' : '.score-title-label')
      .boundingBox())!;
    expect(first.x - left.x).toBeLessThanOrEqual(12);
    const slot = (await bar.locator('h1').boundingBox())!;
    expect(left.x).toBeCloseTo(slot.x, 0);
    const arrow = (await title.locator('.score-title-chevron').boundingBox())!;
    expect(left.x + left.width - arrow.x - arrow.width).toBeLessThanOrEqual(12);
    const center = (await play.boundingBox())!;
    const right = (await download.boundingBox())!;
    expect(left.x + left.width).toBeLessThanOrEqual(right.x);
    if (width < height) expect(center.y).toBeGreaterThanOrEqual(left.y + left.height);
    else {
      expect(center.x).toBeGreaterThanOrEqual(left.x + left.width);
      expect(center.x + center.width).toBeLessThanOrEqual(right.x);
    }
  }
});

for (const mode of ['public', 'marks'] as const) {
  test(
    'show the original ' + mode + ' score link and touch help in the shared toolbar',
    async ({ page }) => {
      await library(page, mode);
      await page.getByRole('button', { name: /First/ }).tap();
      await page.getByRole('button', { name: '二维码' }).tap();
      const qr = page.locator('.score-qr-panel');
      await expect(qr.locator('[data-qr-url]')).toHaveAttribute(
        'data-qr-url',
        mode === 'public'
          ? 'https://ossia.apporz.com/zh/scores/demo/'
          : 'http://192.168.1.1:3212/scores?documentId=demo',
      );
      await expect(qr).toContainText(mode === 'public' ? '移动设备' : '局域网');
      await page.keyboard.press('Escape');
      await page.getByRole('button', { name: '帮助' }).tap();
      const help = page.getByRole('dialog', { name: '帮助' });
      await expect(help).toContainText('双指捏合');
      await expect(help).not.toContainText('按 M');
      await help.getByRole('button', { name: '关闭' }).tap();
      await expect(help).toBeHidden();
    },
  );
}

test('a missing page shows an illustrated message and the phone title uses the free space', async ({
  page,
}) => {
  await library(page, 'playable');
  await page.evaluate(() => {
    const fetch = window.fetch;
    window.fetch = (url, init) =>
      (url instanceof Request ? url.url : String(url)).endsWith('/1.svg')
        ? Promise.resolve(new Response(null, { status: 404 }))
        : fetch(url, init);
  });
  await page.getByRole('button', { name: /First/ }).tap();
  const message = page.getByRole('alert');
  await expect(message).toContainText('无法载入此页');
  await expect(message).not.toContainText('Missing score resource');
  await expect(message.locator('svg')).toBeVisible();
  await page.locator('.topbar-export').click();
  const dialog = page.getByRole('dialog', { name: '分享乐谱' });
  await expect(dialog.getByRole('alert')).toContainText('无法载入预览');
  await expect(dialog.getByRole('button', { name: '重试' })).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: '分享', exact: true })).toBeDisabled();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  const title = page.locator('.mobile-reader h1');
  const actions = page.locator('.topbar-right');
  for (const width of [320, 390, 600]) {
    await page.setViewportSize({ width, height: 844 });
    const box = (await title.boundingBox())!;
    const gap = (await actions.boundingBox())!.x - box.x - box.width;
    expect(gap).toBeGreaterThanOrEqual(0);
    expect(gap).toBeLessThanOrEqual(8);
  }
});

test('a transient local read recovers without switching editions', async ({ page }) => {
  await library(page, 'playable');
  await page.evaluate(() => {
    const fetch = window.fetch;
    let first = true;
    window.fetch = (url, init) => {
      if (first && (url instanceof Request ? url.url : String(url)).endsWith('/1.svg')) {
        first = false;
        return Promise.resolve(new Response(null, { status: 503 }));
      }
      return fetch(url, init);
    };
  });
  await page.getByRole('button', { name: /First/ }).tap();
  await expect(page.locator('.score-drawing svg text')).toHaveText('First');
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('an unsaved stroke retries automatically in fullscreen without a network change', async ({
  page,
}) => {
  await library(page, 'public');
  await page.getByRole('button', { name: /First/ }).tap();
  await page.locator('.score-fullscreen-toggle').tap();
  await page.evaluate(() => {
    window.practice.rejectWrite = true;
  });
  await page.getByRole('button', { name: '画笔', exact: true }).tap();
  await page.locator('.page-host').first().tap();
  const status = page.getByText(/标记未保存/);
  await expect(status).toBeVisible();
  await page.evaluate(() => {
    window.practice.rejectWrite = false;
  });
  await expect(status).toBeHidden();
  await expect(page.locator('.score-freehand-layer circle')).toHaveCount(1);
});
