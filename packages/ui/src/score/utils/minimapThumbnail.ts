import type { Api } from './api.ts';
import { LruCache } from './cache.ts';
import { loadRenderPage } from './renderCache.ts';
import { parseScoreSvg } from './scoreSvg.ts';

const thumbnails = new LruCache<string, string>(96, 12 * 1024 * 1024, (value) => value.length * 2);
let pending = Promise.resolve();

/** Serialize background rasterization across both comparison panes, leaving capacity for the score. */
export function loadThumbnail(api: Api, renderKey: string, page: number, signal: AbortSignal) {
  const size = Math.round(180 * Math.min(2, window.devicePixelRatio));
  const key = [renderKey, page, size].join(':');
  const request = pending.then(async () => {
    if (signal.aborted) return;
    const cached = thumbnails.get(key);
    if (cached) return cached;
    const source = await loadRenderPage(api, renderKey, page, signal, 2);
    if (signal.aborted) return;
    const svg = await parseScoreSvg(source, 'mini-', signal);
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
      if (signal.aborted) return;
      const context = canvas.getContext('2d');
      if (!context) throw new Error('Cannot render score thumbnail');
      context.drawImage(image, 0, 0);
      const data = canvas.toDataURL();
      thumbnails.set(key, data);
      return data;
    } finally {
      URL.revokeObjectURL(url);
    }
  });
  pending = request.then(
    () => {},
    () => {},
  );
  return request;
}
