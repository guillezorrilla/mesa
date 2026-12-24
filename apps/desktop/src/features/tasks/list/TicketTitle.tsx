import type { ListedTicket } from '@mesa/core';
import { CornerDownRight } from 'lucide-react';

/** A ticket's title in a row, marked when it is a subtask. */
export function TicketTitle({ ticket }: { ticket: ListedTicket }) {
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
