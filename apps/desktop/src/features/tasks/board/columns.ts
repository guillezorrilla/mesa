import type { ListedTicket, TrackerColumn } from '@mesa/core';
import { groupByStatus, statusOfGroup } from '@mesa/core/browser';
import type { TicketStatus } from '@/lib/client/sources/tickets';

/** One of the board's columns. */
export type Column = {
  id: string;
  name: string;
  rows: ListedTicket[];
  /** The status it is; a Jira board's column is none, as it may hold several. */
  to?: TicketStatus;
  /** The ids of the statuses it holds, where the tracker says its columns. */
  statuses?: readonly string[];
  /** Its status is in none of the columns the tracker says. */
  stray?: boolean;
};

/** A column per status the tickets have, and with `always` To Do, In Progress and Done. */
const byStatus = (tickets: readonly ListedTicket[], always: boolean): Column[] =>
  groupByStatus(tickets, always).map(({ id, status, category, rows }) => {
    const color = rows[0]?.color;
    return { id, name: status, rows, to: { name: status, category, ...(color ? { color } : {}) } };
  });

/**
 * The tickets' columns: those of the view's tracker (`own`), in its order and empty ones too, then
 * one for each status they hold none of, so that no ticket is hidden; else one per status.
 */
export function columnsOf(
  tickets: readonly ListedTicket[],
  own: readonly TrackerColumn[] | undefined,
): Column[] {
  if (!own) return byStatus(tickets, true);
  const within = (statuses: readonly string[]) => (ticket: ListedTicket) =>
    ticket.statusId !== undefined && statuses.includes(ticket.statusId);
  const mapped = within(own.flatMap(({ statuses }) => statuses));
  const columns = own.map(({ name, statuses, category, color }, at): Column => {
    const to = category && { name, category, ...(color ? { color } : {}) };
    return {
      id: `own:${at}`,
      name,
      statuses,
      rows: tickets.filter(within(statuses)),
      ...(to ? { to } : {}),
    };
  });
  const rest = tickets.filter((ticket) => !mapped(ticket));
  const strays = byStatus(rest, false).map((column) => ({
    ...column,
    stray: true,
    statuses: [...new Set(column.rows.flatMap(({ statusId }) => statusId ?? []))],
  }));
  return [...columns, ...strays];
}

/**
 * Which of `statuses`, those its tracker lets `ticket` move to, a drop on the column can mean:
 * each it holds, or for one that several trackers share the ticket's own tracker's for it.
 */
export function movesTo(
  { to, statuses: held }: Column,
  ticket: ListedTicket,
  statuses: readonly TicketStatus[],
): TicketStatus[] {
  if (held) return statuses.filter(({ statusId }) => statusId && held.includes(statusId));
  const own =
    to && statusOfGroup({ status: to.name, category: to.category }, ticket.category, statuses);
  return own ? [own] : [];
}
