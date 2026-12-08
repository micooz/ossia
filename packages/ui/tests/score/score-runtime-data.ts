import type {
  DocumentState,
  GeometryElement,
  Job,
  RenderGeometry,
  RenderReference,
  Version,
} from '../../src/generated/protocol.ts';

export const hash = 'a'.repeat(64),
  newer = 'b'.repeat(64);
export const firstId = '11111111-1111-4111-8111-111111111111';
export const secondId = '22222222-2222-4222-8222-222222222222';
export const versionId = '33333333-3333-4333-8333-333333333333';
export const olderVersionId = '44444444-4444-4444-8444-444444444444';
const reference: RenderReference = {
  renderKey: hash,
  manifest: {
    sourceHash: hash,
    engineBuildId: 'test',
    optionsHash: hash,
    pages: [1, 2].map((page) => ({ page, path: `${page}.svg`, bytes: 20, sha256: hash })),
    pdf: null,
    midi: null,
    diagnostics: [],
    formatErrors: [],
  },
};
export function scoreDocument(id = firstId): DocumentState {
  return {
    documentId: id,
    title: id === firstId ? '合成钢琴练习' : '另一份乐谱',
    sourcePath: '/synthetic/score.ly',
    headVersionId: versionId,
    sourceHash: hash,
    dirty: false,
    editState: 'idle',
    lastSuccessfulRender: reference.manifest,
    lastCheck: null,
  };
}
export function versionList(documentId: string, count = 2): Version[] {
  const versions: Version[] = [
    {
      versionId,
      documentId,
      seq: 2,
      parentVersionId: olderVersionId,
      sourceHash: hash,
      origin: 'edit',
      author: 'test',
      summary: '当前版本',
      createdAt: '2026-11-10T00:00:00Z',
    },
    {
      versionId: olderVersionId,
      documentId,
      seq: 1,
      parentVersionId: null,
      sourceHash: hash,
      origin: 'import',
      author: 'test',
      summary: '初始版本',
      createdAt: '2026-11-09T00:00:00Z',
    },
  ];
  for (let seq = 3; seq <= count; seq++) {
    const hex = seq.toString(16).padStart(8, '0');
    versions.unshift({
      versionId: `${hex}-aaaa-4aaa-8aaa-${hex.padStart(12, '0')}`,
      documentId,
      seq,
      parentVersionId: versions[0]!.versionId,
      sourceHash: hash,
      origin: 'edit',
      author: 'test',
      summary: `版本 ${seq}`,
      createdAt: '2026-11-10T00:00:00Z',
    });
  }
  return versions;
}
export function geometry(
  elements: GeometryElement[] = [],
  elementsByPage?: Record<number, GeometryElement[]>,
  pageCount = 2,
  renderKey = hash,
): RenderGeometry {
  return {
    renderKey,
    sourceHash: hash,
    pages: Array.from({ length: pageCount }, (_, index) => index + 1).map((page) => ({
      page,
      viewBox: { x0: 0, y0: 0, x1: 100, y1: 140 },
      capability: 'measure',
      reason: null,
      elements: elementsByPage?.[page] ?? elements,
      regions: [0, 1].map((staffIndex) => ({
        locator: { staffIndex, measureStart: page, measureEnd: page, voice: null },
        systemIndex: 0,
        bounds: { x0: 10, x1: 80, y0: 20 + staffIndex * 30, y1: 30 + staffIndex * 30 },
      })),
    })),
  };
}
export function doneJob(id: string, result: unknown): Job {
  return {
    jobId: id,
    documentId: null,
    kind: 'test',
    state: 'done',
    sourceHash: null,
    phase: 'finished',
    result: result as Job['result'],
    error: null,
  };
}
