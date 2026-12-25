import { hash } from '../../../ossia-score-viewer/tests/geometry-data.ts';
import type { DocumentState, Job, RenderReference, Version } from '../../src/generated/protocol.ts';
export { geometry, hash } from '../../../ossia-score-viewer/tests/geometry-data.ts';

export const newer = 'b'.repeat(64);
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
