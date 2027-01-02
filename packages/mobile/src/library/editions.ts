import type { Entry } from '../bridge.ts';

/** Older local copies with no verifiable identity must stay accessible separately. */
export const sourceId = (item: Entry) =>
  item.kind === 'public' ? 'website' : (item.libraryId ?? 'local');
export const scoreId = (item: Entry) => item.scoreId ?? item.id;

/** Group by stable identity. Never merge same-name scores or infer ownership from an address. */
export function groupEditions(entries: Entry[]) {
  const groups = new Map<string, Entry[]>();
  for (const item of entries) {
    const id = scoreId(item);
    const group = groups.get(id);
    if (!group) groups.set(id, [item]);
    else if (!item.archived) group.unshift(item);
    else group.push(item);
  }
  return groups;
}

export function currentScores(entries: Entry[]) {
  return Array.from(groupEditions(entries).values(), (group) => group[0]!);
}
