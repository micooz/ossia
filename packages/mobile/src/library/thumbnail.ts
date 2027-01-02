import { invoke } from '@tauri-apps/api/core';

import type { Entry } from '../bridge.ts';
import { pageCanvas } from '../pageCanvas.ts';

let queue = Promise.resolve();

/** Only one full SVG is decoded at a time, even when a grid appears all at once. */
export function loadThumbnail(
  { id, savedAt }: Pick<Entry, 'id' | 'savedAt'>,
  signal = new AbortController().signal,
) {
  const image = queue
    .then(async () => {
      signal.throwIfAborted();
      const svg = await invoke<string>('first_page', { id, savedAt });
      const {
        ctx: { canvas },
      } = await pageCanvas(svg, { longEdge: 640 }, signal);
      try {
        const png = canvas.toDataURL('image/png');
        return png.startsWith('data:image/png;base64,') ? png.slice(png.indexOf(',') + 1) : null;
      } finally {
        canvas.width = canvas.height = 0;
      }
    })
    .catch(() => null); // A missing or corrupt cover must not block opening or repair.
  queue = image.then(() => {});
  return image;
}
