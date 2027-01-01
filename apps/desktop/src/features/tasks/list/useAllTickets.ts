import type { ListedTicket, ProviderId, TrackerTickets } from '@mesa/core';
import { useState } from 'react';
import { useCall, useCommand } from '@/lib/calls/useCommand';
import type { TicketStatus } from '@/lib/client/sources/tickets';
import { useLatest } from '@/lib/useLatest';
import { inStatus } from './inStatus';
import { rowId } from './rowId';

/** The pages read after the first, of one ask: each tracker's state after its last, and their tickets. */
type Pages = {
  of: string;
  trackers: Partial<Record<ProviderId, TrackerTickets>>;
  tickets: ListedTicket[];
};

/**
 * The tickets `ask` lists in every tracker, a page of each, and `loadMore`, which adds the page
 * after to one tracker's, or asks again for what failed there. `reread` reads the first pages
 * again under the ones added; `refresh` starts over; `place` shows a ticket in the
 * status it moves to.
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
  const now = useLatest(of);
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
    /** The view's own columns, when one tracker alone said them. */
    columns: first?.trackers.length === 1 ? first.trackers[0]?.columns : undefined,
    error: list.error,
    busy: list.busy,
    read: first,
    reread: () => void list.refresh(),
    place: (ticket: ListedTicket, to: TicketStatus) => {
      list.mutate((data) => ({ ...data, tickets: inStatus(data.tickets, ticket, to) }));
      setPages((last) => last && { ...last, tickets: inStatus(last.tickets, ticket, to) });
    },
    refresh: () => {
      setTurn((last) => last + 1);
      return list.refresh();
    },
    reading,
    loadMore: (entry: TrackerTickets) => void loadMore(entry),
  };
}
