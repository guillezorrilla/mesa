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
import { groupByStatus, statusGroupId } from '@mesa/core/browser';
import { useRef, useState } from 'react';
import { rowId } from '@/features/tickets/list/GroupedTickets';
import { type Grouping, groupTickets } from '@/features/tickets/list/groupTickets';
import { useCall } from '@/lib/calls/useCommand';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { BoardCard } from './BoardCard';
import { BoardColumn, type Column } from './BoardColumn';

const idOf = ({ name, category }: TicketStatus) => statusGroupId(name, category);

/**
 * The tickets' columns; by status, each has the status it shows. A card dropped on it moves to its
 * own tracker's status of that group: Linear's Todo in the column Jira's To Do names.
 */
function columnsOf(by: Grouping, tickets: readonly ListedTicket[]): Column[] {
  if (by !== 'status') return groupTickets(by, tickets);
  return groupByStatus(tickets).map(({ id, status, category, rows }) => {
    const color = rows[0]?.color;
    return { id, name: status, rows, to: { name: status, category, ...(color ? { color } : {}) } };
  });
}

/**
 * The tickets as cards in a column per group; a click opens one. By status, a card drags to another
 * column to move its ticket there: while it is held, the statuses its tracker lets it move to that
 * no ticket is in get a column too, and those it cannot move to dim.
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
  const reach = held?.statuses && new Set(held.statuses.map(idOf));
  const others: Column[] = (held?.statuses ?? [])
    .filter((status) => !known.has(idOf(status)))
    .map((to) => ({ id: idOf(to), name: to.name, rows: [], to }));
  const find = (id: unknown) => props.tickets.find((ticket) => rowId(ticket) === id);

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
      (statuses) => statuses?.find((status) => idOf(status) === column.id) ?? to,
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
      <div className="grid min-h-full auto-cols-[minmax(16rem,1fr)] grid-flow-col gap-3 border-t px-5 py-3">
        {[...columns, ...others].map((column) => (
          <BoardColumn
            key={column.id}
            column={column}
            dimmed={
              reach !== undefined &&
              !reach.has(column.id) &&
              !column.rows.some((ticket) => rowId(ticket) === held?.id)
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
