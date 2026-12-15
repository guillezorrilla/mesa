import { MesaError } from '../../lib/result.js';
import type { EachResult } from '../record/each.js';

/** A session, with where it reports now when that is not its `parent` (familyOf). */
type Linked = { id: string; parent?: string; parentNow?: string | null };
/** Where it reports now when that is known (null: no session), else its recorded parent. */
const parentOf = (record: Linked) =>
  record.parentNow === undefined ? record.parent : (record.parentNow ?? undefined);

/** The exact parent-linked subtree, children before parents so a queued child is cancelled first. */
export function descendantOrder<T extends Linked>(records: readonly T[], id: string): T[] {
  const byId = new Map(records.map((record) => [record.id, record]));
  if (!byId.has(id)) throw new MesaError('not_found', `no session ${id}`);
  const children = new Map<string, T[]>();
  for (const record of records) {
    const parent = parentOf(record);
    if (!parent) continue;
    const group = children.get(parent) ?? [];
    group.push(record);
    children.set(parent, group);
  }
  for (const group of children.values()) group.sort((a, b) => a.id.localeCompare(b.id));
  const seen = new Set<string>();
  const ordered: T[] = [];
  const visit = (record: T) => {
    if (seen.has(record.id)) return;
    seen.add(record.id);
    for (const child of children.get(record.id) ?? []) visit(child);
    ordered.push(record);
  };
  visit(byId.get(id) as T);
  return ordered;
}

export type DescendantResult<T> = EachResult<T> & { root: string };
