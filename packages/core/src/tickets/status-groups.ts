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

const bare = (status: string) => status.toLowerCase().replace(/[\s_-]+/g, '');

/**
 * The id of the group a status heads, however a tracker writes its name: Jira's To Do and Linear's
 * Todo are one.
 */
export const statusGroupId = (status: string, category: string) => `${category}:${bare(status)}`;

/** Whether two statuses have one name, however each tracker writes it. */
export const sameStatus = (a: string, b: string) => bare(a) === bare(b);

const RANK = Object.keys(CATEGORIES);
/** A category this version does not know ranks after the known ones. */
const rank = (category: string) => {
  const at = RANK.indexOf(category);
  return at < 0 ? RANK.length : at;
};

/**
 * The tickets grouped by their own status name (Ready apart from In Progress, though Jira files
 * both as in progress), by category (CATEGORIES) and then by name, the tracker's order within one.
 * With `always`, To Do, In Progress and Done are groups also when no ticket is in them;
 * one that a tracker files under another category (a ClickUp custom to do) is not there twice.
 */
// shortcut: names order the statuses of one category; a view of one tracker that says its own
// columns (TrackerColumn) is shown by those instead, and several trackers have no order in common.
export function groupByStatus<T extends { status: string; category: string }>(
  tickets: readonly T[],
  always = false,
): StatusGroup<T>[] {
  const groups = new Map<string, StatusGroup<T>>();
  const main = always ? Object.entries(CATEGORIES) : [];
  for (const [category, status] of main) {
    if (tickets.some((t) => t.category !== category && sameStatus(t.status, status))) continue;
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

// shortcut: told by their English names, as the trackers' categories do not tell a canceled status
// from a finished one, nor a backlog from what is next; a category of their own when one needs it.
const GIVEN_UP =
  /^(cancel|duplicate|declined|rejected|abandoned|invalid|obsolete|won.?t|will not)/i;
const LATER = /^(backlog|triage|icebox)/i;

/**
 * Which of `statuses`, those its tracker lets a ticket in category `from` move to, the group
 * `status` of `category` stands for: the one of that name; else, for To Do, In Progress or Done and
 * a ticket of another category, the first its tracker lists there (GitHub's Closed for Done), a
 * backlog only when it has no other, and never one that gives the ticket up (Canceled). Undefined
 * when it can move to none.
 */
export function statusOfGroup<S extends { name: string; category: string }>(
  { status, category }: { status: string; category: string },
  from: string,
  statuses: readonly S[],
): S | undefined {
  const named = statuses.filter(({ name }) => sameStatus(name, status));
  if (named.length) return named.find((each) => each.category === category) ?? named[0];
  const main = Object.entries(CATEGORIES).find(([, name]) => sameStatus(name, status))?.[0];
  if (!main || main === from) return undefined;
  const open = statuses.filter((each) => each.category === main && !GIVEN_UP.test(each.name));
  return open.find(({ name }) => !LATER.test(name)) ?? open[0];
}
