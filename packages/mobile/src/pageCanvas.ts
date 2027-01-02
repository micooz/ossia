import { parseScoreSvg } from '@ossia/viewer/utils/scoreSvg.ts';

/** Allocate the bounded canvas used for notation and annotation pages. */
export function paper(width: number, height: number, transparent = false) {
  if (width < 1 || height < 1 || width * height > 16777216)
    throw new Error('Invalid canvas dimensions');
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext('2d', { alpha: transparent });
  if (!context) throw new Error('Cannot allocate page');
  if (!transparent) {
    context.fillStyle = 'white';
    context.fillRect(0, 0, width, height);
  }
  return context;
}

/** Rasterize an inert score page at a fixed width or bounded long edge. */
export async function pageCanvas(
  source: string,
  size: { width: number } | { longEdge: number },
  signal: AbortSignal,
  transparent = false,
) {
  const svg = await parseScoreSvg(source, 'page-', signal);
  const box = svg.viewBox.baseVal;
  const scale =
    'longEdge' in size ? size.longEdge / Math.max(box.width, box.height) : size.width / box.width;
  const width = Math.round(box.width * scale);
  const height = Math.round(box.height * scale);
  if (!(width > 0 && height > 0)) throw new Error('Invalid page size');
  svg.setAttribute('width', String(width));
  svg.setAttribute('height', String(height));
  const url = URL.createObjectURL(
    new Blob([new XMLSerializer().serializeToString(svg)], { type: 'image/svg+xml' }),
  );
  const ctx = paper(width, height, transparent);
  try {
    const image = new Image();
    image.src = url;
    await image.decode();
    ctx.drawImage(image, 0, 0, width, height);
  } finally {
    URL.revokeObjectURL(url);
  }
  return { ctx, box };
}
