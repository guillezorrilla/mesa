import type { TicketCategory } from './provider.js';

/**
 * Each status category's name, in the order a ticket list ranks its groups; a name heads the
 * tickets with no status of their own, and the group a board always shows for the category.
 */
const CATEGORIES = {
  new: 'To Do',
  indeterminate: 'In Progress',
  done: 'Done',
} as const satisfies Record<TicketCategory, string>;

type StatusGroup<T extends { category: string }> = {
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
 * With `always`, To Do, In Progress and Done are groups also when no ticket is in them.
 */
// ponytail: names order the statuses of one category; the workflow's own order needs each
// tracker's board configuration, a read (and for Jira a scope) Mesa does not have yet.
export function groupByStatus<T extends { status: string; category: string }>(
  tickets: readonly T[],
  always = false,
): StatusGroup<T>[] {
  const groups = new Map<string, StatusGroup<T>>();
  if (always)
    for (const [category, status] of Object.entries(CATEGORIES)) {
      const id = statusGroupId(status, category);
      groups.set(id, { id, status, category, rows: [] });
    }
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

// shortcut: told by its English name, as only Linear's own type tells a canceled status from a
// finished one; a category of its own when a tracker with other names needs it.
const GIVEN_UP =
  /^(cancel|duplicate|declined|rejected|abandoned|invalid|obsolete|won.?t|will not)/i;

/**
 * Which of `statuses`, those its tracker lets a ticket in category `from` move to, the group
 * `id` of `category` stands for: the one that heads it; else, for To Do, In Progress or Done and a
 * ticket of another category, the first its tracker lists there (GitHub's Closed for Done), but
 * never one that gives the ticket up (Canceled). Undefined when it can move to none.
 */
export function statusOfGroup<S extends { name: string; category: string }>(
  { id, category }: { id: string; category: string },
  from: string,
  statuses: readonly S[],
): S | undefined {
  const named = statuses.find((status) => statusGroupId(status.name, status.category) === id);
  const main = (CATEGORIES as Record<string, string>)[category];
  if (named || category === from || !main || id !== statusGroupId(main, category)) return named;
  return statuses.find((status) => status.category === category && !GIVEN_UP.test(status.name));
}
