import { DndContext } from '@dnd-kit/core';
import type { ListedTicket, TrackerColumn } from '@mesa/core';
import { Fragment, useState } from 'react';
import { PointMenu } from '@/components/controls/PointMenu';
import { DropdownMenuItem, DropdownMenuLabel } from '@/components/ui/dropdown-menu';
import { StatusLabel } from '@/features/tickets/StatusLabel';
import { type Grouping, groupTickets, partOf, type TicketRows } from '../list/groupTickets';
import { rowId, ticketRow } from '../list/rowId';
import { BoardCard } from './BoardCard';
import { BoardCell } from './BoardCell';
import { ColumnHeads, LaneHead } from './BoardHead';
import { type Column, columnsOf } from './columns';
import { underPointer } from './underPointer';
import { type MoveTicket, useBoardDrag } from './useBoardDrag';

/**
 * The tickets as cards in a column per status, the tracker's own columns where the view has them;
 * any other grouping is rows across them, which fold. A click opens a card. It drags to another
 * column to move its ticket there, within its row: what it cannot move to dims while it is held, and
 * a column that holds several statuses it can have shows each to drop it on.
 */
export function TaskBoard(props: {
  tickets: readonly ListedTicket[];
  columns: readonly TrackerColumn[] | undefined;
  grouping: Grouping;
  /** What the tracker calls it. */
  groupedBy: string | undefined;
  opened: string | undefined;
  onOpen: (ticket: ListedTicket) => void;
  onMove: MoveTicket;
}) {
  const { tickets, grouping } = props;
  const [folded, setFolded] = useState<ReadonlySet<string>>(new Set());
  const own = columnsOf(tickets, props.columns);
  const drag = useBoardDrag(tickets, own, props.onMove);
  const { card, picking } = drag;
  const columns = [...own, ...drag.others];
  const lanes =
    grouping === 'status' ? undefined : groupTickets(grouping, tickets, props.groupedBy);
  const toggle = (id: string) => {
    const next = new Set(folded);
    if (!next.delete(id)) next.add(id);
    setFolded(next);
  };
  const [one] = tickets;
  const mixed = tickets.some(({ provider }) => provider !== one?.provider);
  // Said by the row it is in, or the same for all: a ClickUp List's own tasks.
  const sayPart =
    !['epic', 'milestone'].includes(grouping) &&
    (one?.provider !== 'clickup' || tickets.some(({ epic }) => epic?.id !== one.epic?.id));

  const cells = (lane?: TicketRows) =>
    columns.map((column: Column) => {
      const rows = lane ? column.rows.filter((ticket) => lane.rows.includes(ticket)) : column.rows;
      const away = card !== undefined && !column.rows.includes(card);
      const moves = away ? drag.moves(column) : [];
      const elsewhere = card !== undefined && lane !== undefined && !lane.rows.includes(card);
      return (
        <BoardCell
          key={column.id}
          column={column}
          lane={lane}
          open={!elsewhere && moves.length > 0}
          dimmed={elsewhere || (away && drag.read && moves.length === 0)}
          zones={!elsewhere && moves.length > 1 ? moves : []}
        >
          {rows.map((ticket) => (
            <BoardCard
              key={rowId(ticket)}
              ticket={ticket}
              part={sayPart ? partOf(ticket) : undefined}
              selected={rowId(ticket) === props.opened}
              onOpen={() => props.onOpen(ticket)}
            />
          ))}
        </BoardCell>
      );
    });

  return (
    <DndContext
      {...drag.context}
      collisionDetection={underPointer}
      // Its screen-reader text lives in body, not between the columns.
      accessibility={{ container: document.body }}
    >
      {/* As wide as its columns, so its line and right padding reach past the last one. */}
      <div
        className="grid min-h-full min-w-min gap-x-3 border-t px-5 pb-3"
        style={{
          gridTemplateColumns: `repeat(${columns.length}, minmax(13rem, 1fr))`,
          // Alone, the one row reaches the foot of the screen.
          gridTemplateRows: lanes ? undefined : 'auto 1fr',
          alignContent: lanes ? 'start' : undefined,
          rowGap: lanes ? '0.5rem' : undefined,
        }}
      >
        <ColumnHeads columns={columns} apart={lanes !== undefined} />
        {lanes
          ? lanes.map((lane) => (
              <Fragment key={lane.id}>
                <LaneHead
                  lane={lane}
                  // A person is in every tracker, and two can each have a v1.0.
                  tracker={
                    mixed && lane.id && grouping !== 'assignee' ? lane.rows[0]?.provider : undefined
                  }
                  open={!folded.has(lane.id)}
                  onToggle={() => toggle(lane.id)}
                />
                {!folded.has(lane.id) && cells(lane)}
              </Fragment>
            ))
          : cells()}
      </div>
      {picking && (
        <PointMenu
          at={picking.at}
          onClose={() => picking.pick()}
          onClosed={() => ticketRow(rowId(picking.ticket))?.focus()}
        >
          <DropdownMenuLabel>Move {picking.ticket.key} to</DropdownMenuLabel>
          {picking.statuses.map((status) => (
            <DropdownMenuItem key={status.name} onSelect={() => picking.pick(status)}>
              <StatusLabel {...status} />
            </DropdownMenuItem>
          ))}
        </PointMenu>
      )}
    </DndContext>
  );
}
