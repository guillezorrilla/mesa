import { useDroppable } from '@dnd-kit/core';
import type { ListedTicket } from '@mesa/core';
import type { ReactNode } from 'react';
import { clickupHex } from '@/features/tickets/clickup/ClickupStatus';
import { StatusIcon } from '@/features/tickets/StatusIcon';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { cn } from '@/lib/utils';

/** One of the board's columns; `to` is the status a card dropped on it moves to. */
export type Column = { id: string; name: string; rows: ListedTicket[]; to?: TicketStatus };

/** A column's name and count over its cards, tinted while a card is over it. */
export function BoardColumn(props: { column: Column; dimmed: boolean; children: ReactNode }) {
  const { id, name, rows, to } = props.column;
  const { setNodeRef, isOver } = useDroppable({ id, disabled: !to });
  return (
    <section
      ref={setNodeRef}
      aria-label={name}
      data-testid="board-column"
      data-dimmed={props.dimmed || undefined}
      className={cn(
        'flex min-w-0 flex-col gap-2 rounded-lg bg-foreground/3 p-2 transition-opacity',
        isOver && !props.dimmed && 'bg-accent',
        props.dimmed && 'opacity-45',
      )}
    >
      <h2 className="flex h-7 items-center gap-2 px-1 font-medium text-muted-foreground text-xs">
        {to && <StatusIcon category={to.category} color={clickupHex(to.color)} />}
        <span className="truncate first-letter:uppercase">{name}</span>
        <span className="text-muted-foreground/70 tabular-nums">{rows.length}</span>
      </h2>
      {props.children}
    </section>
  );
}
