import type { ListedTicket } from '@mesa/core';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { rowId } from './rowId';

/**
 * `tickets` with `moved` in the status `to`, as a move leaves it: shown so rather than read again,
 * since a tracker's search can answer with the old status for a while (Jira's does).
 */
export const inStatus = (
  tickets: readonly ListedTicket[],
  moved: ListedTicket,
  { name, category, color, statusId }: TicketStatus,
): ListedTicket[] =>
  tickets.map((ticket) => {
    if (rowId(ticket) !== rowId(moved)) return ticket;
    const { color: _, statusId: __, ...rest } = ticket;
    return {
      ...rest,
      status: name,
      category,
      ...(color ? { color } : {}),
      ...(statusId ? { statusId } : {}),
    };
  });
