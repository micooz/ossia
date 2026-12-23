import { expect, test } from 'vite-plus/test';

import {
  centerMinimapPoint,
  followFrame,
  edgeSpeed,
  followStep,
  mapShift,
  minimapLayout,
  minimapPageCount,
  minimapPan,
  minimapRect,
} from '../../../src/score/utils/minimapGeometry.ts';

const view = { left: 640, top: 68, width: 900, height: 620 };
const score = { left: 865, top: -1130, width: 900, height: 1260 * 2 + 24 };
const map = minimapLayout({ width: 158, height: 500 }, score, view, [1260], true);

test('a viewport crossing a gutter includes the full gap and both page fragments', () => {
  const first = minimapRect(map, score, { ...score, height: 1260 });
  const next = minimapRect(map, score, { ...score, top: score.top + 1284, height: 1260 });
  const frame = minimapRect(map, score, view);
  expect(next.top - first.top - first.height).toBeCloseTo(4);
  expect(first.top + first.height - frame.top).toBeCloseTo(62 * map.scale);
  expect(frame.top + frame.height - next.top).toBeCloseTo(534 * map.scale);
  expect(frame.height).toBeCloseTo((view.height - 24) * map.scale + 4);
});
test('horizontal margins remain part of the viewport even when no page intersects it', () => {
  const frame = minimapRect(map, score, { ...view, left: score.left - 1900, width: 1800 });
  expect(frame.left + frame.width).toBeLessThan(map.left);
  expect(frame.width).toBeCloseTo(1800 * map.scale);
});

test('an isolated sheet is centered in a strip with equal opposite margins', () => {
  const sheet = { ...score, height: 1260 };
  const layout = minimapLayout({ width: 158, height: 260 }, sheet, view, [], true);
  expect(layout.width).toBeCloseTo(sheet.width * layout.scale + 20);
  expect(layout.height).toBeCloseTo(sheet.height * layout.scale + 20);
  const page = minimapRect(layout, sheet, sheet);
  expect(page.left + page.width / 2).toBeCloseTo(layout.width / 2);
  expect(page.top + page.height / 2).toBeCloseTo(layout.height / 2);
});

test('the page window rounds up ten percent and respects short scores and the cap', () => {
  expect([1, 3, 4, 20, 40, 41, 60, 100, 120, 500].map(minimapPageCount)).toEqual([
    1, 3, 4, 4, 4, 5, 6, 10, 12, 12,
  ]);
});
test('a hundred pages show ten sheets along the selected axis', () => {
  const vertical = minimapLayout(
    { width: 158, height: 520 },
    { width: 900, height: 128376 },
    view,
    Array.from({ length: 99 }, (_, i) => 1260 + i * 1284),
    true,
  );
  const horizontal = minimapLayout(
    { width: 620, height: 182 },
    { width: 92376, height: 1260 },
    view,
    Array.from({ length: 99 }, (_, i) => 900 + i * 924),
    false,
  );
  expect(vertical.scale * 1260 * 10 + 36).toBeCloseTo(500);
  expect(horizontal.scale * 900 * 10 + 36).toBeCloseTo(600);
});
test('a large viewport at minimum zoom still leaves room to pan the frame', () => {
  const layout = minimapLayout(
    { width: 126, height: 380 },
    { width: 225, height: 315 },
    { width: 1920, height: 1080 },
    [],
    true,
  );
  expect(layout.scale * 1920).toBeCloseTo(110);
});

for (const zoom of [0.25, 0.87, 1, 1.5, 4]) {
  test('panning and centering invert map coordinates at zoom ' + zoom, () => {
    const sheet = { ...score, width: 900 * zoom, height: 1260 * zoom };
    const layout = minimapLayout({ width: 158, height: 260 }, sheet, view, [], true);
    const frame = minimapRect(layout, sheet, view);
    const movement = minimapPan(layout, { x: frame.left, y: frame.top }, 13.25, -19.5);
    const moved = { ...sheet, left: sheet.left + movement.x, top: sheet.top + movement.y };
    const after = minimapRect(layout, moved, view);
    expect(after.left - frame.left).toBeCloseTo(13.25);
    expect(after.top - frame.top).toBeCloseTo(-19.5);
    const point = { x: after.left + after.width / 2, y: after.top + after.height / 2 };
    const target = centerMinimapPoint(layout, sheet, view, point.x, point.y);
    expect(target.x).toBeCloseTo(movement.x);
    expect(target.y).toBeCloseTo(movement.y);
  });
}

test('center reads current pane bounds after resizing before the next paint', () => {
  const resized = { ...view, width: 540, height: 400 };
  const center = centerMinimapPoint(map, score, resized, map.width / 2, map.height / 2);
  expect(score.left + score.width / 2 + center.x).toBeCloseTo(resized.left + 270);
  expect(score.top + score.height / 2 + center.y).toBeCloseTo(resized.top + 200);
});
test('near either canvas edge the pages shift with the viewport without clipping the frame', () => {
  expect(mapShift(-31, 60, 222)).toBe(37);
  expect(mapShift(90, 60, 222)).toBe(0);
  expect(mapShift(199, 60, 222)).toBe(-43);
});
test('following tracks continuous motion and clamps to both ends', () => {
  expect(followFrame(222, 316, 50, 1500)).toBe(230);
  expect(followFrame(222, 317, 50, 1500)).toBe(231);
  expect(followFrame(222, 0, 50, 1500)).toBe(0);
  expect(followFrame(222, 1450, 50, 1500)).toBe(1278);
  expect(followFrame(222, 170, 50, 222)).toBe(0);
});
test('follow easing has the same rate on 60 and 120 Hz screens', () => {
  const once = followStep(100, 160, 222, 16);
  const twice = followStep(followStep(100, 160, 222, 8), 160, 222, 8);
  expect(once).toBeCloseTo(twice);
  expect(once).toBeGreaterThan(100);
  expect(once).toBeLessThan(160);
  expect(followStep(100, 900, 222, 16)).toBe(900);
});
test('edge velocity is symmetric, bounded outside the panel and zero in its interior', () => {
  expect(Math.abs(edgeSpeed(100, 222))).toBe(0);
  expect(edgeSpeed(216, 222)).toBeGreaterThan(edgeSpeed(204, 222));
  expect(edgeSpeed(6, 222)).toBe(-edgeSpeed(216, 222));
  expect(edgeSpeed(-50, 222)).toBe(edgeSpeed(0, 222));
});

for (const vertical of [true, false]) {
  test(
    'mixed sheets and partial gaps round trip in ' +
      (vertical ? 'vertical' : 'horizontal') +
      ' layout',
    () => {
      for (const zoom of [0.25, 0.35, 1, 1.8, 4]) {
        const gaps = [900 * zoom, 2100 * zoom + 24];
        const length = 2800 * zoom + 48;
        const layout = minimapLayout(
          { width: 480, height: 460 },
          vertical ? { width: 600 * zoom, height: length } : { width: length, height: 600 * zoom },
          view,
          gaps,
          vertical,
        );
        const project = vertical ? layout.y : layout.x;
        for (const start of gaps) {
          for (const offset of [-1, 0, 6, 12, 23, 24, 25]) {
            const value = start + offset;
            const coord = project(value);
            if (offset >= 0 && offset <= 24) expect(coord - project(start)).toBeCloseTo(offset / 6);
            const result = layout.unproject(
              layout.left + (vertical ? 0 : coord),
              layout.top + (vertical ? coord : 0),
            );
            expect(vertical ? result.y : result.x).toBeCloseTo(value);
          }
        }
        const from = project(-8),
          to = project(length + 12);
        const delta = minimapPan(
          layout,
          { x: layout.left + (vertical ? 0 : from), y: layout.top + (vertical ? from : 0) },
          vertical ? 0 : to - from,
          vertical ? to - from : 0,
        );
        expect(vertical ? delta.y : delta.x).toBeCloseTo(-length - 20);
      }
    },
  );
}
