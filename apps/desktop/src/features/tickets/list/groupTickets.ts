import type { ListedTicket, Ticket } from '@mesa/core';
import { groupByStatus } from '@mesa/core/browser';
import { assigneesOf } from './Assignees';
import type { TicketGroup } from './GroupedTickets';

/** What a ticket list groups by, in the order its menu shows them, each with its name. */
export const GROUPINGS = {
  status: 'Status',
  assignee: 'Assignee',
  sprint: 'Sprint',
  epic: 'Epic',
} as const;
export type Grouping = keyof typeof GROUPINGS;

type Grouped = Pick<Ticket, 'status' | 'category' | 'assignee' | 'assignees' | 'provider'> &
  Partial<Pick<ListedTicket, 'sprint' | 'epic'>>;

const NONE = { assignee: 'Unassigned', sprint: 'No sprint', epic: 'No epic' };

/** The group `ticket` is in; undefined when it has none. A person is one across trackers, by name. */
function groupOf(by: Exclude<Grouping, 'status'>, ticket: Grouped) {
  if (by === 'assignee') {
    const [name] = assigneesOf(ticket);
    return name ? { id: name.toLowerCase(), name } : undefined;
  }
  const group = ticket[by];
  return group ? { id: `${ticket.provider}:${group.id}`, name: group.name } : undefined;
}

/**
 * The tickets under one heading each: by status as groupByStatus orders them, the done ones folded;
 * else by name, those with none last.
 */
export function groupTickets<T extends Grouped>(
  by: Grouping,
  tickets: readonly T[],
): TicketGroup<T>[] {
  if (by === 'status')
    return groupByStatus(tickets).map(({ id, status, category, rows }) => ({
      id,
      name: status,
      folded: category === 'done',
      rows,
    }));
  const groups = new Map<string, TicketGroup<T>>();
  const none: TicketGroup<T> = { id: '', name: NONE[by], rows: [] };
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
