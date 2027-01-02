import { invoke } from '@tauri-apps/api/core';

import type {
  ScoreOffer,
  ScoreClaim,
  ScoreCopyRequest,
  ScoreCopyResult,
} from '../../generated/protocol.ts';

const MIME = 'application/x-ossia-score-transfer';
const PREFIX = 'ossia-score-v2 ';
const UUID = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i;

function identifier() {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  bytes[6] = (bytes[6]! & 15) | 64;
  bytes[8] = (bytes[8]! & 63) | 128;
  return Array.from(
    bytes,
    (n, i) => ([4, 6, 8, 10].includes(i) ? '-' : '') + n.toString(16).padStart(2, '0'),
  ).join('');
}

// During dragover only the types are readable. WebKit may strip our custom
// type but keep the plain ticket alongside Chrome's HTML preview.
export function scoreDropKind(data: DataTransfer, target: EventTarget | null) {
  if (data.types.includes(MIME)) return 'score';
  // Dragged filenames can be hidden until drop in protected data mode.
  if (data.types.includes('Files')) {
    const file = data.files[0];
    if (file && (data.files.length !== 1 || !/\.ossia$/i.test(file.name))) return 'reject';
    return 'package';
  }
  if (data.types.includes('text/uri-list') || !data.types.includes('text/plain')) return 'reject';
  if (target instanceof Element && target.closest('input,textarea,[contenteditable]'))
    return 'text';
  return 'score';
}

export function readScoreOffer(data: DataTransfer): ScoreOffer | null {
  const raw = data.getData(MIME) || data.getData('text/plain');
  if (raw.startsWith('ossia-score-v1 ')) throw new Error('score-copy-incompatible');
  if (!raw.startsWith(PREFIX) || raw.length > 8192) return null;
  try {
    const { source, ticket, origin, ca } = JSON.parse(raw.slice(PREFIX.length));
    if (
      typeof source !== 'string' ||
      typeof ticket !== 'string' ||
      typeof origin !== 'string' ||
      (ca !== undefined &&
        (typeof ca !== 'string' || !ca.startsWith('-----BEGIN CERTIFICATE-----'))) ||
      !UUID.test(source) ||
      !UUID.test(ticket)
    )
      return null;
    return { source, ticket, origin, ca };
  } catch {
    return null;
  }
}

async function post(
  path: string,
  body: ScoreCopyRequest | { offer: ScoreOffer; documentId: string },
  signal?: AbortSignal,
) {
  const response = await fetch(path, {
    method: 'POST',
    credentials: 'same-origin',
    redirect: 'error',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
    signal,
  });
  if (response.status === 401) throw new Error('score-copy-unauthorized');
  if (response.status === 410) throw new Error('score-copy-expired');
  if (response.status === 429) throw new Error('score-copy-busy');
  if (response.status === 404) throw new Error('score-copy-incompatible');
  if (!response.ok) throw (await response.json()).error;
  return response.json();
}

function command(
  native: boolean,
  args: ScoreCopyRequest,
  signal?: AbortSignal,
): Promise<ScoreCopyResult> {
  return native
    ? invoke('management_score_copy', { args })
    : post('/api/v1/library/score-copy', args, signal);
}

// A live card can have a full-page SVG overflowing its clipped thumbnail.
// Keep the drag image independent of the grid and its neighbouring rows.
export function scoreDragPreview(card: HTMLElement) {
  const preview = document.createElement('div');
  preview.className = 'score-drag-preview';
  preview.setAttribute('aria-hidden', 'true');
  const image = card.querySelector<HTMLImageElement>('.score-preview-image');
  if (image?.complete && image.naturalWidth) preview.append(image.cloneNode());
  const title = document.createElement('span');
  title.textContent = card.querySelector('.score-card-title')?.textContent ?? '';
  preview.append(title);
  return preview;
}

// Chrome's cross-process drag image is opaque to AppKit. Supply a bounded
// raster of the visible thumbnail so the destination can draw it independently.
export function addMacScorePreview(data: DataTransfer, preview: HTMLElement) {
  const image = preview.querySelector('img');
  const title = preview.querySelector('span');
  if (!image?.naturalWidth || !title) return;
  const canvas = document.createElement('canvas');
  canvas.width = 360;
  canvas.height = 292;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  ctx.scale(2, 2);
  ctx.beginPath();
  ctx.roundRect(0, 0, 180, 146, 10);
  ctx.clip();
  const style = getComputedStyle(preview);
  ctx.fillStyle = style.backgroundColor;
  ctx.fillRect(0, 0, 180, 146);
  ctx.save();
  ctx.fillStyle = 'white';
  ctx.fillRect(0, 0, 180, 113);
  ctx.beginPath();
  ctx.rect(9, 9, 162, 104);
  ctx.clip();
  const scale = Math.max(162 / image.naturalWidth, 104 / image.naturalHeight);
  const width = image.naturalWidth * scale;
  ctx.drawImage(image, (180 - width) / 2, 9, width, image.naturalHeight * scale);
  ctx.restore();
  ctx.fillStyle = style.color;
  ctx.font = getComputedStyle(title).font;
  const text = Array.from(title.textContent ?? '').slice(0, 80);
  let label = text.join('');
  while (text.length && ctx.measureText(label).width > 160) {
    text.pop();
    label = text.join('') + '…';
  }
  ctx.fillText(label, 10, 133);
  data.setData('text/html', `<span data-ossia-preview="${canvas.toDataURL()}"></span>`);
}

export function offerScore(
  data: DataTransfer,
  native: boolean,
  source: string,
  origin: string,
  documentId: string,
  ca?: string,
) {
  const offer = { source, ticket: identifier(), origin, ca };
  const payload = PREFIX + JSON.stringify(offer);
  data.effectAllowed = 'copy';
  // Some WebViews retain only plain text across process boundaries.
  data.setData('text/plain', payload);
  data.setData(MIME, payload);
  if (ca) return post('/api/v1/library/copy-once/prepare', { offer, documentId });
  return command(native, { kind: 'prepare', offer, documentId });
}

export async function receiveScore(
  native: boolean,
  offer: ScoreOffer,
  target: string,
  signal: AbortSignal,
  progress: (offset: number, total: number) => void,
) {
  if (offer.source === target) throw new Error('score-copy-self');
  const request: ScoreClaim = { offer, target, claim: identifier(), offset: 0 };
  // Allow time for the source user to respond and for the approved export to finish.
  const deadline = Date.now() + (offer.ca ? 220000 : 30000);
  const cancel = () => {
    void command(native, { kind: 'cancel', ticket: offer.ticket }).catch(() => {});
  };
  signal.addEventListener('abort', cancel, { once: true });
  try {
    while (!signal.aborted) {
      const result = await command(native, { kind: 'receive', request }, signal);
      if (signal.aborted) break;
      switch (result.kind) {
        case 'copied':
          return result;
        case 'progress':
          request.offset = result.offset;
          progress(result.offset, result.total);
          break;
        case 'waiting':
          if (Date.now() > deadline) throw new Error('score-copy-expired');
          await new Promise((resolve) => window.setTimeout(resolve, offer.ca ? 750 : 100));
          break;
        default:
          throw new Error('score-copy-incompatible');
      }
    }
    throw new DOMException('Cancelled', 'AbortError');
  } catch (error) {
    if (!signal.aborted) cancel();
    throw error;
  } finally {
    signal.removeEventListener('abort', cancel);
  }
}
