import type { ListedTicket, ProviderId } from '@mesa/core';
import { groupByStatus } from '@mesa/core/browser';
import { assigneesOf } from '@/features/tickets/list/Assignees';

/** What tickets group by, in the order the menu shows them, each with its name. */
export const GROUPINGS = {
  status: 'Status',
  assignee: 'Assignee',
  sprint: 'Sprint',
  epic: 'Epic',
  milestone: 'Milestone',
} as const;
export type Grouping = keyof typeof GROUPINGS;
/** The groupings there are for the tickets listed, each by its tracker's word. */
export type Groupings = { status: string } & Partial<Record<Grouping, string>>;

const { status, assignee, sprint, epic, milestone } = GROUPINGS;
/** What each tracker has to group by; what Linear and ClickUp have for an epic is named theirs. */
const OF_TRACKER: Record<ProviderId, Groupings> = {
  jira: { status, assignee, sprint, epic },
  linear: { status, assignee, sprint: 'Cycle', epic: 'Project' },
  clickup: { status, assignee, epic: 'List' },
  github: { status, assignee, milestone },
};
/** `tracker`'s groupings; with none, those of every tracker in one list, by words that fit each. */
export const groupingsOf = (tracker: ProviderId | undefined): Groupings =>
  tracker ? OF_TRACKER[tracker] : { status, assignee, sprint, epic: 'Epic or project' };

/** The bigger work a ticket is part of, and what its tracker calls that; undefined with none. */
export function partOf(ticket: ListedTicket) {
  const by = ticket.epic ? 'epic' : 'milestone';
  const part = ticket[by];
  if (!part) return undefined;
  return { name: part.name, kind: OF_TRACKER[ticket.provider][by] ?? GROUPINGS[by] };
}

/** Tickets under one heading; `folded` at first. */
export type TicketRows = { id: string; name: string; folded?: boolean; rows: ListedTicket[] };

/** The group `ticket` is in; undefined when it has none. A person is one across trackers, by name. */
function groupOf(by: Exclude<Grouping, 'status'>, ticket: ListedTicket) {
  if (by === 'assignee') {
    const [name] = assigneesOf(ticket);
    return name ? { id: name.toLowerCase(), name } : undefined;
  }
  // In one list of every tracker, a GitHub issue's milestone stands with the others' epics.
  const group = by === 'epic' ? (ticket.epic ?? ticket.milestone) : ticket[by];
  return group ? { id: `${ticket.provider}:${group.id}`, name: group.name } : undefined;
}

/**
 * The tickets under one heading each: by status as groupByStatus orders them, the done ones folded;
 * else by name, those with none last, under no `word` (the grouping's in `groupingsOf`).
 */
export function groupTickets(
  by: Grouping,
  tickets: readonly ListedTicket[],
  word: string = GROUPINGS[by],
): TicketRows[] {
  if (by === 'status')
    return groupByStatus(tickets).map(({ id, status, category, rows }) => ({
      id,
      name: status,
      folded: category === 'done',
      rows,
    }));
  const groups = new Map<string, TicketRows>();
  const name = by === 'assignee' ? 'Unassigned' : `No ${word.toLowerCase()}`;
  const none: TicketRows = { id: '', name, rows: [] };
  for (const ticket of tickets) {
    const of = groupOf(by, ticket);
    const group = of ? (groups.get(of.id) ?? { ...of, rows: [] }) : none;
    if (of) groups.set(of.id, group);
    group.rows.push(ticket);
  }
  const named = [...groups.values()].sort((a, b) =>
    a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: 'base' }),
  );
  return none.rows.length ? [...named, none] : named;
}
