import type { Ticket } from '@mesa/core';
import { clickupHex } from '../clickup/ClickupStatus';
import { LiveDot } from '../LiveDot';
import { StatusIcon } from '../StatusIcon';
import { Assignees } from './Assignees';
import { GroupedTickets, rowId } from './GroupedTickets';
import { groupTickets } from './groupTickets';
import { TicketTitle } from './TicketTitle';

/**
 * A project's tickets grouped by status, done groups collapsed at first. Each row is one line:
 * status, key, title, a Live dot when a session works from it, and the assignee. ↑ and ↓ move the
 * selection.
 */
export function TicketList(props: {
  tickets: readonly Ticket[];
  /** A key as the row shows it (GitHub's #12). */
  shortKey?: (key: string) => string;
  selected: string | undefined;
  onSelect: (key: string) => void;
}) {
  const picked = props.tickets.find((ticket) => ticket.key === props.selected);
  const select = (ticket: Ticket) => props.onSelect(ticket.key);
  return (
    <div className="py-1.5">
      <GroupedTickets
        groups={groupTickets('status', props.tickets)}
        selected={picked && rowId(picked)}
        onSelect={select}
        onMove={select}
        rowClassName="grid-cols-[auto_auto_minmax(0,1fr)_auto] gap-2.5 px-4 py-2 text-sm"
      >
        {(ticket) => (
          <>
            <StatusIcon category={ticket.category} color={clickupHex(ticket.color)} />
            <span className="w-[4.5rem] truncate font-mono text-xs text-muted-foreground">
              {props.shortKey?.(ticket.key) ?? ticket.key}
            </span>
            <span className="flex min-w-0 items-center gap-1.5">
              <TicketTitle ticket={ticket} />
            </span>
            <span className="flex items-center gap-2">
              {ticket.sessions.length > 0 && <LiveDot />}
              <Assignees ticket={ticket} />
            </span>
          </>
        )}
      </GroupedTickets>
    </div>
  );
}
