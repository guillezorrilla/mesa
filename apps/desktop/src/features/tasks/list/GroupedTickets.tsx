import type { ListedTicket } from '@mesa/core';
import { ChevronDown } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { cn } from '@/lib/utils';
import type { TicketRows } from './groupTickets';
import { rowId, ticketRow } from './rowId';

/**
 * Tickets in groups that fold, each row one line that `children` draws and a click picks. ↑ and ↓
 * go from row to row, and once one is picked they pick the row they reach.
 */
export function GroupedTickets(props: {
  groups: readonly TicketRows[];
  /** The rowId of the one picked. */
  selected: string | undefined;
  onSelect: (ticket: ListedTicket) => void;
  rowClassName: string;
  children: (ticket: ListedTicket) => ReactNode;
}) {
  const { groups } = props;
  // The groups the person opened or closed; the rest are as they start.
  const [picked, setPicked] = useState<ReadonlyMap<string, boolean>>(new Map());
  const isOpen = (group: TicketRows) => picked.get(group.id) ?? !group.folded;
  const move = (step: number) => {
    const order = groups.flatMap((group) => (isOpen(group) ? group.rows : []));
    const from = (document.activeElement as HTMLElement | null)?.dataset.ticket ?? props.selected;
    const at = order.findIndex((ticket) => rowId(ticket) === from);
    const next = order[Math.min(order.length - 1, Math.max(0, at + step))];
    if (!next) return;
    ticketRow(rowId(next))?.focus();
    if (props.selected !== undefined) props.onSelect(next);
  };
  return (
    <div
      role="listbox"
      aria-label="Tickets"
      tabIndex={-1}
      className="outline-none"
      onKeyDown={(event) => {
        if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
        event.preventDefault();
        move(event.key === 'ArrowDown' ? 1 : -1);
      }}
    >
      {groups.map((group) => {
        const open = isOpen(group);
        return (
          <div key={group.id}>
            <button
              type="button"
              aria-expanded={open}
              className="flex h-10 w-full items-center gap-2 px-5 pt-3 pb-1 text-xs font-medium text-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring focus-visible:-outline-offset-2"
              onClick={() => setPicked(new Map(picked).set(group.id, !open))}
            >
              <ChevronDown
                aria-hidden
                className={cn('size-3 transition-transform', !open && '-rotate-90')}
              />
              <span className="inline-block first-letter:uppercase">{group.name}</span>
              <span className="text-muted-foreground/70 tabular-nums">{group.rows.length}</span>
            </button>
            {open &&
              group.rows.map((ticket) => (
                <button
                  key={rowId(ticket)}
                  type="button"
                  role="option"
                  data-ticket={rowId(ticket)}
                  data-testid="ticket-row"
                  aria-selected={rowId(ticket) === props.selected}
                  className={cn(
                    'grid w-full items-center text-left hover:bg-accent/60 focus-visible:bg-accent/60 focus-visible:outline-2 focus-visible:outline-ring focus-visible:-outline-offset-2 aria-selected:bg-accent',
                    props.rowClassName,
                  )}
                  onClick={() => props.onSelect(ticket)}
                >
                  {props.children(ticket)}
                </button>
              ))}
          </div>
        );
      })}
    </div>
  );
}
