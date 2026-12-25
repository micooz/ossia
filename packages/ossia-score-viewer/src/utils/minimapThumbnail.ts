import type { ScoreSource } from './api.ts';
import { LruCache } from './cache.ts';
import { MinimapQueue } from './minimapQueue.ts';
import { loadRenderPage } from './renderCache.ts';
import { parseScoreSvg } from './scoreSvg.ts';

const thumbnails = new LruCache<string, Blob>(96, 12 * 1024 * 1024, (value) => value.size);
const queue = new MinimapQueue();

/** Stop uncached thumbnail preparation while either pane is moving. */
export function pauseThumbnails() {
  queue.pause();
}

// Chromium may delay PNG callbacks during scrolling, blocking the serial queue.
// Request high-quality WebP and accept the browser’s PNG fallback.
export function encodeThumbnail(canvas: Pick<HTMLCanvasElement, 'toBlob'>) {
  return new Promise<Blob>((resolve, reject) =>
    canvas.toBlob(
      (blob) => {
        if (blob) resolve(blob);
        else reject(new Error('Cannot encode score thumbnail'));
      },
      'image/webp',
      1,
    ),
  );
}

function checkCancelled(signal: AbortSignal) {
  if (signal.aborted) throw signal.reason;
}

/** Serialize background rasterization across both comparison panes, leaving capacity for the score. */
export function loadThumbnail(
  api: ScoreSource,
  renderKey: string,
  page: number,
  subscription: AbortSignal,
  visible: () => boolean,
) {
  const size = Math.round(180 * Math.min(2, window.devicePixelRatio));
  const key = [renderKey, page, size].join(':');
  const hit = thumbnails.get(key);
  if (hit) return Promise.resolve(hit);
  return queue.add(subscription, visible, async (signal) => {
    // The other pane may have filled the cache while this request waited.
    const cached = thumbnails.get(key);
    if (cached) return cached;
    const source = await loadRenderPage(api, renderKey, page, signal, 2);
    checkCancelled(signal);
    const svg = await parseScoreSvg(
      source,
      'mini-',
      signal,
      visible() ? 'user-visible' : 'background',
    );
    checkCancelled(signal);
    const box = svg.viewBox.baseVal;
    const scale = size / Math.max(box.width, box.height);
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.round(box.width * scale));
    canvas.height = Math.max(1, Math.round(box.height * scale));
    svg.setAttribute('width', String(canvas.width));
    svg.setAttribute('height', String(canvas.height));
    const image = new Image();
    const url = URL.createObjectURL(
      new Blob([new XMLSerializer().serializeToString(svg)], { type: 'image/svg+xml' }),
    );
    try {
      image.src = url;
      await image.decode();
      checkCancelled(signal);
      const context = canvas.getContext('2d');
      if (!context) throw new Error('Cannot render score thumbnail');
      context.drawImage(image, 0, 0);
      const data = await encodeThumbnail(canvas);
      checkCancelled(signal);
      thumbnails.set(key, data);
      return data;
    } finally {
      URL.revokeObjectURL(url);
    }
  });
}
