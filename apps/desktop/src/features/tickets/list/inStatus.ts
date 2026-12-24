import type { Ticket } from '@mesa/core';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { rowId } from './GroupedTickets';

/**
 * `tickets` with `moved` in the status `to`, as a move leaves it: shown so rather than read again,
 * since a tracker's search can answer with the old status for a while (Jira's does).
 */
export const inStatus = <T extends Pick<Ticket, 'id' | 'site' | 'status' | 'category' | 'color'>>(
  tickets: readonly T[],
  moved: { id: string; site?: string },
  { name, category, color }: TicketStatus,
): T[] =>
  tickets.map((ticket) => {
    if (rowId(ticket) !== rowId(moved)) return ticket;
    const { color: _, ...rest } = ticket;
    return { ...rest, status: name, category, ...(color ? { color } : {}) } as T;
  });
