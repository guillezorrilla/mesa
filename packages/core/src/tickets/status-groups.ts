import type { TicketCategory } from './provider.js';

/**
 * Each status category's name, in the order a ticket list ranks its groups; a name heads a group
 * only for tickets with no status of their own.
 */
export const CATEGORIES = {
  new: 'To do',
  indeterminate: 'In progress',
  done: 'Done',
} as const satisfies Record<TicketCategory, string>;

export type StatusGroup<T extends { category: string }> = {
  id: string;
  status: string;
  category: T['category'];
  rows: T[];
};

/**
 * The id of the group a status heads, however a tracker writes its name: Jira's To Do and Linear's
 * Todo are one.
 */
export const statusGroupId = (status: string, category: string) =>
  `${category}:${status.toLowerCase().replace(/[\s_-]+/g, '')}`;

const RANK = Object.keys(CATEGORIES);
/** A category this version does not know ranks after the known ones. */
const rank = (category: string) => {
  const at = RANK.indexOf(category);
  return at < 0 ? RANK.length : at;
};

/**
 * The tickets grouped by their own status name (Ready apart from In Progress, though Jira files
 * both as in progress), by category (CATEGORIES) and then by name, the tracker's order within one.
 */
// ponytail: names order the statuses of one category; the workflow's own order needs each
// tracker's board configuration, a read (and for Jira a scope) Mesa does not have yet.
export function groupByStatus<T extends { status: string; category: string }>(
  tickets: readonly T[],
): StatusGroup<T>[] {
  const groups = new Map<string, StatusGroup<T>>();
  for (const ticket of tickets) {
    const { category } = ticket;
    const status = ticket.status || (CATEGORIES as Record<string, string>)[category] || category;
    const id = statusGroupId(status, category);
    const group: StatusGroup<T> = groups.get(id) ?? { id, status, category, rows: [] };
    groups.set(id, group);
    // Of its spellings the first by code point, To Do before Todo, whichever ticket comes first.
    if (status < group.status) group.status = status;
    group.rows.push(ticket);
  }
  return [...groups.values()].sort(
    (a, b) =>
      rank(a.category) - rank(b.category) ||
      a.status.localeCompare(b.status, undefined, { sensitivity: 'base' }),
  );
}
