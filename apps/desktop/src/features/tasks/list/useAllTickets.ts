import type { ListedTicket, ProviderId, TrackerTickets } from '@mesa/core';
import { useLayoutEffect, useRef, useState } from 'react';
import { rowId } from '@/features/tickets/list/GroupedTickets';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import type { TicketStatus } from '@/lib/client/sources/tickets';

/** The pages read after the first, of one ask: each tracker's state after its last, and their tickets. */
type Pages = {
  of: string;
  trackers: Partial<Record<ProviderId, TrackerTickets>>;
  tickets: ListedTicket[];
};

/**
 * The tickets `ask` lists in every tracker, a page of each, and `loadMore`, which adds the page
 * after to one tracker's, or asks again for what failed there. `reread` reads the first pages
 * again under the ones added; `refresh` starts over; `place` shows a ticket in another status
 * before its tracker says so.
 */
export function useAllTickets(ask: {
  tracker?: ProviderId;
  scope?: string;
  view?: string;
  withSession?: boolean;
  mine?: boolean;
}) {
  const list = useCommand('tickets.all', ask);
  const call = useCall();
  const first = list.data;
  const [turn, setTurn] = useState(0);
  // A page that lands after another ask, or after starting over, counts for nothing.
  const of = `${turn} ${JSON.stringify(ask)}`;
  const now = useRef(of);
  useLayoutEffect(() => {
    now.current = of;
  }, [of]);
  const [kept, setPages] = useState<Pages>();
  const pages = kept?.of === of ? kept : undefined;
  const [reading, setReading] = useState<readonly ProviderId[]>([]);
  const listed = first?.tickets ?? [];
  const known = new Set(listed.map(rowId));
  const loadMore = async ({ tracker, next }: TrackerTickets) => {
    if (!next) return;
    setReading((others) => [...others, tracker]);
    const page = await call('tickets.all', { ...ask, tracker, after: next });
    setReading((others) => others.filter((each) => each !== tracker));
    if (now.current !== of) return;
    const entry = page.ok
      ? page.data.trackers.find((each) => each.tracker === tracker)
      : { tracker, more: false, next, error: page.error.message };
    setPages((last) => {
      const had = last?.of === of ? last : { of, trackers: {}, tickets: [] };
      const ids = new Set(had.tickets.map(rowId));
      const added = page.ok ? page.data.tickets.filter((ticket) => !ids.has(rowId(ticket))) : [];
      return {
        of,
        trackers: { ...had.trackers, ...(entry ? { [tracker]: entry } : {}) },
        tickets: [...had.tickets, ...added],
      };
    });
  };
  return {
    trackers: first?.trackers.map((each) => pages?.trackers[each.tracker] ?? each),
    tickets: [
      ...listed,
      ...(pages?.tickets.filter((ticket) => first && !known.has(rowId(ticket))) ?? []),
    ],
    error: list.error,
    busy: list.busy,
    read: first,
    reread: () => void list.refresh(),
    place: (ticket: ListedTicket, { name, category, color }: TicketStatus) => {
      const id = rowId(ticket);
      const placed = (all: ListedTicket[]) =>
        all.map((each) => {
          if (rowId(each) !== id) return each;
          const { color: _, ...rest } = each;
          return { ...rest, status: name, category, ...(color ? { color } : {}) };
        });
      list.mutate((data) => ({ ...data, tickets: placed(data.tickets) }));
      setPages((last) => last && { ...last, tickets: placed(last.tickets) });
    },
    refresh: () => {
      setTurn((last) => last + 1);
      void list.refresh();
    },
    reading,
    loadMore: (entry: TrackerTickets) => void loadMore(entry),
  };
}
