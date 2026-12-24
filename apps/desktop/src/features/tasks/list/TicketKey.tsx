import type { ListedTicket } from '@mesa/core';
import { TrackerIcon } from '@/features/tickets/tracker/TrackerIcon';
import { TRACKERS } from '@/features/tickets/tracker/trackers';

/** A ticket's tracker and its key there. */
export function TicketKey({ ticket }: { ticket: ListedTicket }) {
  return (
    <span className="flex min-w-0 items-center gap-2">
      <TrackerIcon tracker={ticket.provider} className="size-3.5 shrink-0" />
      <span className="truncate font-mono text-muted-foreground text-xs">
        {TRACKERS[ticket.provider].shortKey(ticket.key)}
      </span>
    </span>
  );
}
