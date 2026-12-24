import {
  DndContext,
  type DragEndEvent,
  type DragStartEvent,
  PointerSensor,
  pointerWithin,
  useSensor,
  useSensors,
} from '@dnd-kit/core';
import type { ListedTicket } from '@mesa/core';
import { groupByStatus, sameStatus, statusGroupId, statusOfGroup } from '@mesa/core/browser';
import { useRef, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { type Grouping, groupTickets } from '../list/groupTickets';
import { rowId } from '../list/rowId';
import { BoardCard } from './BoardCard';
import { BoardColumn, type Column } from './BoardColumn';

const idOf = ({ name, category }: TicketStatus) => statusGroupId(name, category);

/**
 * The tickets' columns; by status, each has the status it shows, and To Do, In Progress and Done
 * are always there. A closed GitHub issue is in Done, since Closed is GitHub's only done status.
 */
function columnsOf(by: Grouping, tickets: readonly ListedTicket[]): Column[] {
  if (by !== 'status') return groupTickets(by, tickets);
  const isClosed = (ticket: ListedTicket) =>
    ticket.provider === 'github' && ticket.category === 'done';
  const closed = tickets.filter(isClosed);
  const groups = groupByStatus(
    tickets.filter((ticket) => !isClosed(ticket)),
    true,
  );
  groups.find(({ status }) => sameStatus(status, 'Done'))?.rows.push(...closed);
  return groups.map(({ id, status, category, rows }) => {
    const color = rows[0]?.color;
    return { id, name: status, rows, to: { name: status, category, ...(color ? { color } : {}) } };
  });
}

/** The one of `statuses` that `ticket`, dropped on `column`, moves to: its own tracker's for it. */
const ownOf = ({ to }: Column, ticket: ListedTicket, statuses: readonly TicketStatus[]) =>
  to && statusOfGroup({ status: to.name, category: to.category }, ticket.category, statuses);

/**
 * The tickets as cards in a column per group; a click opens one. By status, a card drags to another
 * column to move its ticket there: while it is held, the statuses its tracker lets it move to that
 * have no column get one too, and the columns it cannot move to dim.
 */
export function TaskBoard(props: {
  tickets: readonly ListedTicket[];
  grouping: Grouping;
  opened: string | undefined;
  onOpen: (ticket: ListedTicket) => void;
  /** To the column's status, and to `own`, the one its tracker has for it, once that is read. */
  onMove: (ticket: ListedTicket, to: TicketStatus, own: Promise<TicketStatus>) => void;
}) {
  const call = useCall();
  const [held, setHeld] = useState<{ id: string; statuses?: TicketStatus[] }>();
  // A card can be dropped before its statuses are read.
  const reading = useRef<Promise<TicketStatus[] | undefined>>(undefined);
  // A press that moves less than this still opens the card.
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));
  const columns = columnsOf(props.grouping, props.tickets);
  const known = new Set(columns.map(({ id }) => id));
  const find = (id: unknown) => props.tickets.find((ticket) => rowId(ticket) === id);
  const card = find(held?.id);
  const statuses = held?.statuses ?? [];
  /** Whether a shown column already stands for it: by its name, or as its category's only one (GitHub's Closed is Done). */
  const hasColumn = (status: TicketStatus) =>
    columns.some(
      (column) =>
        card &&
        ownOf(column, card, statuses) === status &&
        (sameStatus(column.name, status.name) ||
          statuses.every((each) => each === status || each.category !== status.category)),
    );
  const others: Column[] = statuses
    .filter((status) => !known.has(idOf(status)) && !hasColumn(status))
    .map((to) => ({ id: idOf(to), name: to.name, rows: [], to }));

  const hold = async ({ active }: DragStartEvent) => {
    const id = String(active.id);
    const ticket = find(id);
    if (!ticket) return;
    setHeld({ id });
    reading.current = call('tickets.statuses', { id: ticket.id, site: ticket.site }).then((read) =>
      read.ok ? read.data.statuses : undefined,
    );
    const statuses = await reading.current;
    // One that did not read is said by the move itself.
    if (statuses) setHeld((now) => (now?.id === id ? { id, statuses } : now));
  };
  const drop = ({ active, over }: DragEndEvent) => {
    setHeld(undefined);
    const ticket = find(active.id);
    const column = [...columns, ...others].find(({ id }) => id === over?.id);
    const to = column?.to;
    if (!ticket || !to || column.rows.includes(ticket)) return;
    const own = Promise.resolve(reading.current).then(
      // With none, its tracker refuses the column's own, and says where the ticket can go.
      (statuses) => ownOf(column, ticket, statuses ?? []) ?? to,
    );
    props.onMove(ticket, to, own);
  };
  return (
    <DndContext
      sensors={sensors}
      collisionDetection={pointerWithin}
      onDragStart={(event) => void hold(event)}
      onDragEnd={drop}
      onDragCancel={() => setHeld(undefined)}
      // Its screen-reader text lives in body, not between the columns.
      accessibility={{ container: document.body }}
    >
      {/* As wide as its columns, so its line and right padding reach past the last one. */}
      <div className="grid min-h-full min-w-min auto-cols-[minmax(16rem,1fr)] grid-flow-col gap-3 border-t px-5 py-3">
        {[...columns, ...others].map((column) => (
          <BoardColumn
            key={column.id}
            column={column}
            dimmed={
              card !== undefined &&
              held?.statuses !== undefined &&
              !ownOf(column, card, held.statuses) &&
              !column.rows.includes(card)
            }
          >
            {column.rows.map((ticket) => (
              <BoardCard
                key={rowId(ticket)}
                ticket={ticket}
                draggable={props.grouping === 'status'}
                selected={rowId(ticket) === props.opened}
                onOpen={() => props.onOpen(ticket)}
              />
            ))}
          </BoardColumn>
        ))}
      </div>
    </DndContext>
  );
}
