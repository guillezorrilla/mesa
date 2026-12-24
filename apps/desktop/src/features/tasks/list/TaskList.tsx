import type { ListedTicket } from '@mesa/core';
import { clickupHex } from '@/features/tickets/clickup/ClickupStatus';
import { Assignees, assigneesOf } from '@/features/tickets/list/Assignees';
import { GroupedTickets } from '@/features/tickets/list/GroupedTickets';
import { type Grouping, groupTickets } from '@/features/tickets/list/groupTickets';
import { TicketTitle } from '@/features/tickets/list/TicketTitle';
import { StatusIcon } from '@/features/tickets/StatusIcon';
import { cn } from '@/lib/utils';
import { PriorityBadge } from './PriorityBadge';
import { SessionChip } from './SessionChip';
import { TicketKey } from './TicketKey';

/** The columns; a narrow list leaves out Priority and the assignee's name. */
const COLUMNS =
  'grid gap-3 px-5 grid-cols-[minmax(6rem,1fr)_minmax(0,6fr)_minmax(6rem,1.2fr)_1.25rem_minmax(8rem,1.6fr)] @4xl:grid-cols-[minmax(6rem,1fr)_minmax(0,6fr)_minmax(7rem,1.1fr)_minmax(4rem,.7fr)_minmax(7rem,1.2fr)_minmax(9rem,1.6fr)]';

/** The tickets of every tracker in columns, grouped; a click opens one. */
export function TaskList(props: {
  tickets: readonly ListedTicket[];
  grouping: Grouping;
  opened: string | undefined;
  onOpen: (ticket: ListedTicket) => void;
}) {
  return (
    <>
      <div
        aria-hidden
        className={cn(
          COLUMNS,
          'sticky top-0 z-10 h-9 items-center border-y bg-background text-muted-foreground text-xs',
        )}
      >
        <span>Key</span>
        <span>Title</span>
        <span>Status</span>
        <span className="hidden @4xl:block">Priority</span>
        <span>
          <span className="hidden @4xl:inline">Assignee</span>
        </span>
        <span>Session</span>
      </div>
      <GroupedTickets
        // Each grouping folds its own.
        key={props.grouping}
        groups={groupTickets(props.grouping, props.tickets)}
        selected={props.opened}
        onSelect={props.onOpen}
        onMove={props.opened === undefined ? undefined : props.onOpen}
        headClassName="h-10 px-5 pt-3 pb-1"
        rowClassName={cn(COLUMNS, 'h-11 border-b border-border/60 text-[13px]')}
      >
        {(ticket) => {
          const [first, ...others] = assigneesOf(ticket);
          return (
            <>
              <TicketKey ticket={ticket} />
              <span className="flex min-w-0 items-center gap-2 font-medium">
                <TicketTitle ticket={ticket} />
                <span className="max-w-1/3 shrink-0 truncate font-normal text-muted-foreground text-xs">
                  {ticket.scope.name}
                </span>
              </span>
              <span className="inline-flex h-6 min-w-0 max-w-full items-center gap-1.5 justify-self-start rounded-full bg-foreground/6 pr-2.5 pl-1.5 text-xs">
                <StatusIcon category={ticket.category} color={clickupHex(ticket.color)} />
                <span className="truncate first-letter:uppercase">{ticket.status}</span>
              </span>
              <span className="hidden min-w-0 @4xl:flex">
                <PriorityBadge priority={ticket.priority} />
              </span>
              <span className="flex min-w-0 items-center gap-1.5 text-muted-foreground text-xs">
                <Assignees ticket={ticket} />
                <span className="hidden truncate @4xl:inline">
                  {first ?? 'Unassigned'}
                  {others.length > 0 && ` +${others.length}`}
                </span>
              </span>
              <SessionChip sessions={ticket.sessions} />
            </>
          );
        }}
      </GroupedTickets>
    </>
  );
}
