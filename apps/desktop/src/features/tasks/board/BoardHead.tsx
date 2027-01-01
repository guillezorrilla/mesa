import type { ProviderId } from '@mesa/core';
import { ChevronDown } from 'lucide-react';
import { StatusLabel } from '@/features/tickets/StatusLabel';
import { TrackerIcon } from '@/features/tickets/tracker/TrackerIcon';
import { cn } from '@/lib/utils';
import type { TicketRows } from '../list/groupTickets';
import type { Column } from './columns';

/** The columns' names and counts, which stay in sight over their cards. */
export function ColumnHeads(props: { columns: readonly Column[]; apart: boolean }) {
  return (
    <div className="sticky top-0 z-10 col-span-full grid grid-cols-subgrid bg-background pt-3">
      {props.columns.map(({ id, name, rows, to, stray }) => (
        <h2
          key={id}
          data-testid="board-head"
          className={cn(
            'flex h-9 min-w-0 items-center gap-2 bg-foreground/3 px-3 font-medium text-muted-foreground text-xs',
            props.apart ? 'rounded-lg' : 'rounded-t-lg',
          )}
        >
          {to ? <StatusLabel {...to} /> : <span className="truncate">{name}</span>}
          <span className="tabular-nums">{rows.length}</span>
          {stray && (
            <span
              title="The board in the tracker has no column for this status"
              className="ml-auto shrink-0 font-normal"
            >
              Not on the board
            </span>
          )}
        </h2>
      ))}
    </div>
  );
}

/** The name of a row of the board, which folds it. */
export function LaneHead(props: {
  lane: TicketRows;
  /** The tracker it is from, where the board has several. */
  tracker: ProviderId | undefined;
  open: boolean;
  onToggle: () => void;
}) {
  const { lane, open } = props;
  return (
    <h3 className="col-span-full border-t pt-1.5">
      <button
        type="button"
        aria-expanded={open}
        data-testid="board-lane"
        className="sticky left-5 flex h-8 max-w-[min(40rem,80vw)] items-center gap-2 rounded-md px-1.5 font-medium text-[13px] outline-none hover:bg-accent focus-visible:ring-[3px] focus-visible:ring-ring/80"
        onClick={props.onToggle}
      >
        <ChevronDown
          aria-hidden
          className={cn(
            'size-3.5 shrink-0 text-muted-foreground transition-transform motion-reduce:transition-none',
            !open && '-rotate-90',
          )}
        />
        {props.tracker && <TrackerIcon tracker={props.tracker} className="size-3.5 shrink-0" />}
        <span className="truncate">{lane.name}</span>
        <span className="font-normal text-muted-foreground text-xs tabular-nums">
          {lane.rows.length}
        </span>
      </button>
    </h3>
  );
}
