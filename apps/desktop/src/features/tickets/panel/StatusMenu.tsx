import type { ListedTicket } from '@mesa/core';
import { ChevronDown } from 'lucide-react';
import { ChoiceMenuItem } from '@/components/controls/ChoiceMenuItem';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useOptional } from '@/lib/calls/useCommand';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { StatusLabel } from '../StatusLabel';

type Picks = { ticket: ListedTicket; onPick: (status: TicketStatus) => void };

/** The ticket's status, checked, and those its tracker lets it move to, read as the menu opens. */
function Statuses({ ticket, onPick }: Picks) {
  const read = useOptional('tickets.statuses', { id: ticket.id, site: ticket.site });
  const others = read.data?.statuses.filter(({ name }) => name !== ticket.status);
  const said = read.error?.message ?? (others ? 'No other status' : 'Reading its statuses...');
  return (
    <>
      <ChoiceMenuItem checked onSelect={() => {}}>
        <StatusLabel name={ticket.status} category={ticket.category} color={ticket.color} />
      </ChoiceMenuItem>
      {others?.map((status) => (
        <ChoiceMenuItem key={status.name} checked={false} onSelect={() => onPick(status)}>
          <StatusLabel {...status} />
        </ChoiceMenuItem>
      ))}
      {!others?.length && (
        <p role="status" className="max-w-64 px-2 py-1.5 text-muted-foreground text-xs">
          {said}
        </p>
      )}
    </>
  );
}

/** A ticket's status, as a button whose menu moves the ticket to another. */
export function StatusMenu({ ticket, onPick }: Picks) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          title="Change status"
          data-testid="ticket-status"
          className="inline-flex h-8 max-w-full items-center gap-2 rounded-full border bg-foreground/4 px-2.5 font-medium outline-none hover:bg-accent focus-visible:ring-[3px] focus-visible:ring-ring/80"
        >
          <StatusLabel name={ticket.status} category={ticket.category} color={ticket.color} />
          <ChevronDown aria-hidden className="size-3.5 text-muted-foreground" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        <Statuses ticket={ticket} onPick={onPick} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
