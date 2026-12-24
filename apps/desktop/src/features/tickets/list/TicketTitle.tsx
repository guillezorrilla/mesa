import type { Ticket } from '@mesa/core';
import { CornerDownRight } from 'lucide-react';

/** A ticket's title in a row, marked when it is a subtask. */
export function TicketTitle({ ticket }: { ticket: Pick<Ticket, 'summary' | 'parent'> }) {
  return (
    <>
      {ticket.parent && (
        <CornerDownRight
          role="img"
          aria-label="Subtask"
          className="size-3 shrink-0 text-muted-foreground"
        />
      )}
      <span className="truncate">{ticket.summary}</span>
    </>
  );
}
