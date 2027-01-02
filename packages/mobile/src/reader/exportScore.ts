import type { ScoreSource } from '@ossia/viewer';
import type { ExportSettings } from '@ossia/viewer/components/exportSettings.ts';
import type { RenderReference, ScoreMarks } from '@ossia/viewer/protocol';
import {
  annotationOccurrences,
  ANNOTATION_PIN_SIZE,
} from '@ossia/viewer/utils/annotationGeometry.ts';
import { DRAWING_COLORS } from '@ossia/viewer/utils/drawing.ts';
import { exportBaseName } from '@ossia/viewer/utils/exportDownload.ts';
import { loadRenderGeometry, loadRenderPage } from '@ossia/viewer/utils/renderCache.ts';
import { BASE_PAGE_WIDTH } from '@ossia/viewer/utils/scoreLayout.ts';
import { createUuid } from '@ossia/viewer/utils/uuid.ts';
import { invoke } from '@tauri-apps/api/core';

import { pageCanvas, paper } from '../pageCanvas.ts';

/** Snapshot the open edition and its local marks, including unsynchronized edits. */
export interface ExportSource {
  api: ScoreSource;
  render: RenderReference;
  title: string;
  marks: ScoreMarks;
}

const command = 'plugin:ossia-native|share';
const edge = 3200;

async function append(id: string, canvas: HTMLCanvasElement, signal: AbortSignal) {
  try {
    signal.throwIfAborted();
    const url = canvas.toDataURL('image/png');
    if (!url.startsWith('data:image/png;base64,')) throw new Error('Cannot encode page');
    await invoke(command, { action: 'page', id, png: url.slice(url.indexOf(',') + 1) });
  } finally {
    canvas.width = canvas.height = 0;
  }
}

// Print text in a separate numbered key so even long notes never cover the notation.
async function appendNotes(id: string, marks: ScoreMarks, signal: AbortSignal) {
  const width = 2263;
  const margin = 128;
  const lineHeight = 68;
  let context = paper(width, edge);
  let y = margin;
  function setup() {
    context.fillStyle = 'black';
    context.font = '48px system-ui';
    context.textBaseline = 'top';
  }
  setup();
  for (const [index, annotation] of marks.annotations.entries()) {
    let line = index + 1 + '.  ';
    for (const char of annotation.text + '\n') {
      if (char === '\n' || context.measureText(line + char).width > width - 2 * margin) {
        if (y + lineHeight > edge - margin) {
          await append(id, context.canvas, signal);
          context = paper(width, edge);
          setup();
          y = margin;
        }
        context.fillText(line, margin, y);
        y += lineHeight;
        line = '';
      }
      if (char !== '\n') line += char;
    }
    y += lineHeight / 2;
  }
  await append(id, context.canvas, signal);
}

/** Rasterize one sanitized page at a time and present only finished files to iOS. */
export async function exportScore(
  { api, render, title, marks }: ExportSource,
  settings: ExportSettings,
  signal: AbortSignal,
  progress: (page: number) => void,
) {
  const pdf = settings.format === 'pdf';
  const pages = [...render.manifest.pages].sort((a, b) => a.page - b.page);
  const selected = settings.pageRangeEnabled
    ? pages.slice(settings.pageStart - 1, settings.pageEnd)
    : pages;
  const id = createUuid();
  const key = render.renderKey;
  const geometry = marks.annotations.length ? await loadRenderGeometry(api, key) : null;
  // Keep the numbered appendix scoped to the pages being shared.
  if (geometry && settings.pageRangeEnabled) {
    const included = new Set(selected.map((item) => item.page));
    const ids = new Set(
      geometry.pages
        .filter((page) => included.has(page.page))
        .flatMap((page) =>
          annotationOccurrences(page, marks.annotations).map((item) => item.annotation.id),
        ),
    );
    marks = { ...marks, annotations: marks.annotations.filter((item) => ids.has(item.id)) };
  }
  signal.throwIfAborted();
  await invoke(command, { action: 'start', id, title: exportBaseName(title), pdf });
  try {
    for (const [index, { page }] of selected.entries()) {
      signal.throwIfAborted();
      progress(index + 1);
      const source = await loadRenderPage(api, key, page, signal, page);
      const { ctx, box } = await pageCanvas(
        source,
        pdf ? { longEdge: edge } : { width: settings.width },
        signal,
        !pdf && settings.pngTransparent,
      );
      const { width, height } = ctx.canvas;
      ctx.lineCap = ctx.lineJoin = 'round';
      for (const stroke of marks.strokes) {
        if (stroke.page !== page || !stroke.points.length) continue;
        const first = stroke.points[0]!;
        ctx.lineWidth = width * stroke.width;
        ctx.fillStyle = ctx.strokeStyle = DRAWING_COLORS[stroke.color ?? 'black'];
        ctx.beginPath();
        if (stroke.points.length === 1) {
          ctx.arc(first.x * width, first.y * height, ctx.lineWidth / 2, 0, 2 * Math.PI);
          ctx.fill();
        } else {
          for (const point of stroke.points) ctx.lineTo(point.x * width, point.y * height);
          ctx.stroke();
        }
      }
      const layout = geometry?.pages.find((item) => item.page === page);
      if (geometry && !layout) throw new Error('Missing page geometry');
      if (layout) {
        const radius = (width * ANNOTATION_PIN_SIZE) / (2 * BASE_PAGE_WIDTH);
        ctx.font = `bold ${radius * 1.3}px system-ui`;
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        for (const { pin, index } of annotationOccurrences(layout, marks.annotations)) {
          const x = ((pin.x - box.x) * width) / box.width;
          const y = ((pin.y - box.y) * height) / box.height;
          ctx.beginPath();
          ctx.arc(x, y, radius, 0, Math.PI * 2);
          ctx.fillStyle = '#ffcc00';
          ctx.fill();
          ctx.fillStyle = 'black';
          ctx.fillText(String(index + 1), x, y, radius * 1.65);
        }
      }
      await append(id, ctx.canvas, signal);
    }
    if (marks.annotations.length) await appendNotes(id, marks, signal);
    signal.throwIfAborted();
  } catch (error) {
    await invoke(command, { action: 'cancel', id });
    throw error;
  }
  progress(0);
  return invoke<{ completed: boolean }>(command, { action: 'present', id });
}
