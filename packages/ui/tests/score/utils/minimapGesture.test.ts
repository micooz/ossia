import { expect, test } from 'vite-plus/test';

import {
  moveMinimapGesture,
  startMinimapGesture,
} from '../../../src/score/utils/minimapGesture.ts';

const start = { x: 30, y: 70 };

test('jitter before release remains a tap and does not accumulate', () => {
  const gesture = startMinimapGesture(7, start, true, 'touch');
  for (const x of [31, 29, 32, 27, 33])
    expect(moveMinimapGesture(gesture, { x, y: 70 })).toBeUndefined();
  expect(gesture.moving).toBe(false);
});

test('touch scrolling outside the frame suppresses a jump without panning the canvas', () => {
  const gesture = startMinimapGesture(2, start, false, 'touch');
  expect(moveMinimapGesture(gesture, { x: 30, y: 95 })).toBeUndefined();
  expect(moveMinimapGesture(gesture, start)).toBeUndefined();
  expect(gesture.moving).toBe(true);
});

for (const pointer of ['mouse', 'pen', 'touch']) {
  test(
    pointer + ' keeps the frame grab point and applies even a one-pixel reversal after drag starts',
    () => {
      const gesture = startMinimapGesture(1, start, true, pointer);
      expect(moveMinimapGesture(gesture, { x: 33, y: 70 })).toBeUndefined();
      expect(moveMinimapGesture(gesture, { x: 33, y: 74 })).toEqual({
        type: 'pan',
        point: { x: 3, y: 4 },
      });
      expect(moveMinimapGesture(gesture, { x: 32, y: 74 })).toEqual({
        type: 'pan',
        point: { x: -1, y: 0 },
      });
    },
  );
}
for (const pointer of ['mouse', 'pen']) {
  test(pointer + ' outside the frame centers only once then pans continuously', () => {
    const gesture = startMinimapGesture(4, start, false, pointer);
    expect(moveMinimapGesture(gesture, { x: 30, y: 74 })).toEqual({
      type: 'center',
      point: { x: 30, y: 74 },
    });
    expect(moveMinimapGesture(gesture, { x: 12, y: 63 })).toEqual({
      type: 'pan',
      point: { x: -18, y: -11 },
    });
  });
}
