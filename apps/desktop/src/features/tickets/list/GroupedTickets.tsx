import { ChevronDown } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { cn } from '@/lib/utils';

/** Tickets under one heading; `folded` at first. */
export type TicketGroup<T> = { id: string; name: string; folded?: boolean; rows: T[] };

type Ticketed = { id: string; site?: string };

/** What tells `ticket` from every other row: two sites can each have a TIDE-1. */
export const rowId = ({ id, site }: Ticketed) => (site ? `${id}@${site}` : id);

/** The row in the list whose rowId is `id`. */
export const ticketRow = (id: string | undefined) =>
  [...document.querySelectorAll<HTMLElement>('[data-ticket]')].find(
    (row) => row.dataset.ticket === id,
  );

/**
 * Tickets in groups that fold, each row one line that `children` draws and a click picks. ↑ and ↓
 * go from row to row, and `onMove` hears where to.
 */
export function GroupedTickets<T extends Ticketed>(props: {
  groups: readonly TicketGroup<T>[];
  /** The rowId of the one picked. */
  selected: string | undefined;
  onSelect: (ticket: T) => void;
  onMove?: ((ticket: T) => void) | undefined;
  headClassName?: string;
  rowClassName: string;
  children: (ticket: T) => ReactNode;
}) {
  const { groups } = props;
  // The groups the person opened or closed; the rest are as they start.
  const [picked, setPicked] = useState<ReadonlyMap<string, boolean>>(new Map());
  const isOpen = (group: TicketGroup<T>) => picked.get(group.id) ?? !group.folded;
  const move = (step: number) => {
    const order = groups.flatMap((group) => (isOpen(group) ? group.rows : []));
    const from = (document.activeElement as HTMLElement | null)?.dataset.ticket ?? props.selected;
    const at = order.findIndex((ticket) => rowId(ticket) === from);
    const next = order[Math.min(order.length - 1, Math.max(0, at + step))];
    if (!next) return;
    ticketRow(rowId(next))?.focus();
    props.onMove?.(next);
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
              className={cn(
                'flex w-full items-center gap-2 px-4 pt-2.5 pb-1.5 text-xs font-medium text-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring focus-visible:-outline-offset-2',
                props.headClassName,
              )}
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
