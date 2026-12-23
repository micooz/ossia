import { expect, test } from 'vite-plus/test';

import { encodeThumbnail } from '../../../src/score/utils/minimapThumbnail.ts';

test('asynchronous WebP encoding accepts a browser PNG fallback', async () => {
  const blob = new Blob(['image'], { type: 'image/png' });
  let finish: BlobCallback | undefined;
  const output = encodeThumbnail({
    toBlob(callback, type, quality) {
      expect(type).toBe('image/webp');
      expect(quality).toBe(1);
      finish = callback;
    },
  });
  expect(finish).toBeDefined();
  finish!(blob);
  await expect(output).resolves.toBe(blob);
});

test('an empty encoding result rejects instead of caching a broken image', async () => {
  await expect(
    encodeThumbnail({
      toBlob(callback) {
        callback(null);
      },
    }),
  ).rejects.toThrow('Cannot encode score thumbnail');
});
