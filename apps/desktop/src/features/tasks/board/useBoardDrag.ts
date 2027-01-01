import {
  type DragEndEvent,
  type DragStartEvent,
  PointerSensor,
  useSensor,
  useSensors,
} from '@dnd-kit/core';
import type { ListedTicket } from '@mesa/core';
import { sameStatus, statusGroupId } from '@mesa/core/browser';
import { useEffect, useRef, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { useCall } from '@/lib/calls/useCommand';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { rowId } from '../list/rowId';
import { type Column, movesTo } from './columns';

const idOf = ({ name, category }: TicketStatus) => statusGroupId(name, category);

/** What a place a card drops on stands for: its column, and one of that column's statuses. */
export type DropPlace = { column: string; status?: TicketStatus };

/** To the column's status, and to `own`, the one its tracker has for it, once that is known. */
export type MoveTicket = (
  ticket: ListedTicket,
  to: TicketStatus,
  own: Promise<TicketStatus | undefined>,
) => void;

/**
 * A card held over the board: its tracker is asked where it can go, which says what each column
 * takes (`moves`) and, where the tracker has no columns of its own, gives the statuses without one
 * a column (`others`). One dropped on a column of several statuses before they were read is
 * `picking` among them.
 */
export function useBoardDrag(
  tickets: readonly ListedTicket[],
  columns: readonly Column[],
  onMove: MoveTicket,
) {
  const call = useCall();
  const toast = useToast();
  const [held, setHeld] = useState<{ id: string; statuses?: TicketStatus[] }>();
  const [picking, setPicking] = useState<{
    ticket: ListedTicket;
    at: { x: number; y: number };
    statuses: TicketStatus[];
    pick: (status?: TicketStatus) => void;
  }>();
  // A card can be dropped before its statuses are read.
  const reading = useRef<Promise<{ statuses?: TicketStatus[]; error?: string }>>(undefined);
  // The move that waits on `picking`: it ends with no status once its menu cannot show, or the card
  // could not be moved again.
  const waiting = useRef<(status?: TicketStatus) => void>(undefined);
  const shown = useRef(false);
  useEffect(() => {
    shown.current = true;
    return () => {
      shown.current = false;
      waiting.current?.();
    };
  }, []);
  // A press that moves less than this still opens the card.
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));
  const find = (id: unknown) => tickets.find((ticket) => rowId(ticket) === id);
  const card = find(held?.id);
  const statuses = held?.statuses ?? [];
  const moves = (column: Column) => (card ? movesTo(column, card, statuses) : []);

  const known = new Set(columns.map(({ id }) => id));
  /** Whether a shown column already stands for it: by its name, or as its category's only one (GitHub's Closed is Done). */
  const hasColumn = (status: TicketStatus) =>
    columns.some(
      (column) =>
        moves(column)[0] === status &&
        (sameStatus(column.name, status.name) ||
          statuses.every((each) => each === status || each.category !== status.category)),
    );
  const ofTracker = columns.some((column) => column.statuses);
  /** Where its tracker has columns, those say it: a ClickUp List can have statuses its Space has not. */
  const isHeld = ({ statusId }: TicketStatus) =>
    !statusId || columns.some((column) => column.statuses?.includes(statusId));
  const others: Column[] = statuses
    .filter((each) => (ofTracker ? !isHeld(each) : !known.has(idOf(each)) && !hasColumn(each)))
    .map((to) => ({
      id: idOf(to),
      name: to.name,
      rows: [],
      to,
      ...(ofTracker && to.statusId ? { statuses: [to.statusId], stray: true } : {}),
    }));

  const hold = async ({ active }: DragStartEvent) => {
    const id = String(active.id);
    const ticket = find(id);
    if (!ticket) return;
    setHeld({ id });
    reading.current = call('tickets.statuses', { id: ticket.id, site: ticket.site }).then((read) =>
      read.ok ? { statuses: read.data.statuses } : { error: read.error.message },
    );
    const { statuses } = await reading.current;
    // One that did not read is said once it is dropped.
    if (statuses) setHeld((now) => (now?.id === id ? { id, statuses } : now));
  };

  const drop = ({ active, over, activatorEvent, delta }: DragEndEvent) => {
    setHeld(undefined);
    const ticket = find(active.id);
    const place = over?.data.current as DropPlace | undefined;
    const column = [...columns, ...others].find(({ id }) => id === place?.column);
    if (!ticket || !column || column.rows.includes(ticket)) return;
    const { to, statuses: ids } = column;
    const { clientX, clientY } = activatorEvent as PointerEvent;
    const at = { x: clientX + delta.x, y: clientY + delta.y };
    const own = async () => {
      if (place?.status) return place.status;
      const { statuses = [], error } = (await reading.current) ?? {};
      const can = movesTo(column, ticket, statuses);
      if (can.length > 1)
        return new Promise<TicketStatus | undefined>((pick) => {
          waiting.current?.();
          waiting.current = pick;
          if (shown.current) setPicking({ ticket, at, statuses: can, pick });
          else pick(undefined);
        });
      // With none, its tracker refuses a shared column's own, and says where the ticket can go.
      if (can[0] || !ids) return can[0] ?? to;
      const rest = statuses.map(({ name }) => name).join(', ') || 'no other status';
      toast(error ?? `${ticket.key} cannot move to ${column.name} now; it can move to ${rest}`);
    };
    // Shown in the column at once, by the first status it holds until the ticket's own is known.
    const first = { name: column.name, category: ticket.category, ...to };
    onMove(ticket, place?.status ?? { ...first, ...(ids?.[0] ? { statusId: ids[0] } : {}) }, own());
  };

  return {
    /** The ticket held, and whether where it can go is known. */
    card,
    read: held?.statuses !== undefined,
    moves,
    others,
    picking: picking && {
      ...picking,
      pick: (status?: TicketStatus) => {
        picking.pick(status);
        setPicking(undefined);
      },
    },
    context: {
      sensors,
      onDragStart: (event: DragStartEvent) => void hold(event),
      onDragEnd: drop,
      onDragCancel: () => setHeld(undefined),
    },
  };
}
