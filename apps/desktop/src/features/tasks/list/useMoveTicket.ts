import type { ListedTicket } from '@mesa/core';
import { useRef } from 'react';
import { useRun } from '@/lib/calls/useCommand';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { rowId } from './rowId';

/**
 * Moves a ticket to another status in its tracker. `place` puts its card there: where it was dropped
 * at once, then in the tracker's `own` status, and back when the tracker refuses or there is none.
 */
export function useMoveTicket(place: (ticket: ListedTicket, to: TicketStatus) => void) {
  const run = useRun();
  const moving = useRef(new Set<string>());
  return async (ticket: ListedTicket, to: TicketStatus, own: Promise<TicketStatus | undefined>) => {
    const { id, site, status: name, category, color, statusId } = ticket;
    // One move of a ticket at a time, so the first's answer never undoes the second.
    if (moving.current.has(rowId(ticket))) return;
    moving.current.add(rowId(ticket));
    place(ticket, to);
    const next = await own;
    if (next) place(ticket, next);
    if (!next || !(await run('tickets.move', { id, site, status: next.name })))
      place(ticket, {
        name,
        category,
        ...(color ? { color } : {}),
        ...(statusId ? { statusId } : {}),
      });
    moving.current.delete(rowId(ticket));
  };
}
