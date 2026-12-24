import { ChevronDown } from 'lucide-react';
import type { ReactNode } from 'react';
import { ChoiceMenuItem } from '@/components/controls/ChoiceMenuItem';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useOptional } from '@/lib/calls/useCommand';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { clickupHex } from '../clickup/ClickupStatus';
import { StatusIcon } from '../StatusIcon';
import type { PanelTicket } from './ticketFields';

type Picks = { ticket: PanelTicket; onPick: (status: TicketStatus) => void };

/** The ticket's status, checked, and those its tracker lets it move to, read as the menu opens. */
function Statuses({ ticket, onPick }: Picks) {
  const read = useOptional('tickets.statuses', { id: ticket.id, site: ticket.site });
  const others = read.data?.statuses.filter(({ name }) => name !== ticket.status);
  const said = read.error?.message ?? (others ? 'No other status' : 'Reading its statuses...');
  return (
    <>
      <ChoiceMenuItem checked onSelect={() => {}}>
        <StatusIcon category={ticket.category} color={clickupHex(ticket.color)} />
        <span className="first-letter:uppercase">{ticket.status}</span>
      </ChoiceMenuItem>
      {others?.map((status) => (
        <ChoiceMenuItem key={status.name} checked={false} onSelect={() => onPick(status)}>
          <StatusIcon category={status.category} color={clickupHex(status.color)} />
          <span className="first-letter:uppercase">{status.name}</span>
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

/** A ticket's status, drawn by `children`, as a button whose menu moves the ticket to another. */
export function StatusMenu(props: Picks & { disabled: boolean; children: ReactNode }) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          title="Change status"
          data-testid="ticket-status"
          disabled={props.disabled}
          className="-ml-1.5 inline-flex items-center gap-2 rounded-md px-1.5 py-1 outline-none hover:bg-accent focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:opacity-50"
        >
          {props.children}
          <ChevronDown aria-hidden className="size-3.5 text-muted-foreground" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        <Statuses ticket={props.ticket} onPick={props.onPick} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
