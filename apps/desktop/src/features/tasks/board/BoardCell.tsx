import { useDroppable } from '@dnd-kit/core';
import type { ReactNode } from 'react';
import { StatusLabel } from '@/features/tickets/StatusLabel';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { cn } from '@/lib/utils';
import type { Column } from './columns';
import type { DropPlace } from './useBoardDrag';

/** One status of a column that holds several, to drop the held card on. */
function StatusZone(props: { id: string; column: string; status: TicketStatus }) {
  const data: DropPlace = { column: props.column, status: props.status };
  const { setNodeRef, isOver } = useDroppable({ id: props.id, data: { ...data } });
  return (
    <div
      ref={setNodeRef}
      data-testid="status-zone"
      className={cn(
        'flex min-h-14 items-center justify-center gap-2 rounded-md border border-dashed border-foreground/30 bg-card px-3 font-medium text-xs',
        isOver && 'border-ring border-solid bg-accent',
      )}
    >
      <StatusLabel {...props.status} />
    </div>
  );
}

/**
 * A column's cards, all of them or those of one row, outlined while the held
 * one can go there and tinted while it is over them. While `zones`
 * has the held card's ways into it, each takes the drop in the cards' place.
 */
export function BoardCell(props: {
  column: Column;
  /** The row it is in, by its id and name. */
  lane: { id: string; name: string } | undefined;
  /** The held card can go here. */
  open: boolean;
  dimmed: boolean;
  zones: readonly TicketStatus[];
  children: ReactNode;
}) {
  const { column, lane, zones } = props;
  const id = lane ? `${lane.id} ${column.id}` : column.id;
  const data: DropPlace = { column: column.id };
  const disabled = props.dimmed || zones.length > 0;
  const { setNodeRef, isOver } = useDroppable({ id, data: { ...data }, disabled });
  return (
    <section
      ref={setNodeRef}
      aria-label={lane ? `${lane.name}, ${column.name}` : column.name}
      data-testid="board-column"
      data-dimmed={props.dimmed || undefined}
      className={cn(
        'grid min-w-0 bg-foreground/3 p-2 transition-opacity',
        lane ? 'rounded-lg' : 'rounded-b-lg pt-0',
        props.open && 'outline outline-foreground/35 outline-dashed -outline-offset-1',
        isOver && 'bg-accent',
        props.dimmed && 'opacity-45',
      )}
    >
      <div className="flex min-w-0 flex-col gap-2 [grid-area:1/1]">{props.children}</div>
      {zones.length > 0 && (
        <div className="z-5 [grid-area:1/1]">
          {/* In sight however long the column is. */}
          <div className="sticky top-12 grid h-full max-h-[60vh] auto-rows-fr gap-2">
            {zones.map((status) => (
              <StatusZone
                key={status.name}
                id={`${id} ${status.name}`}
                column={column.id}
                status={status}
              />
            ))}
          </div>
        </div>
      )}
    </section>
  );
}
