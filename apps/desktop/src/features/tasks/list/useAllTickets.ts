import type { ListedTicket, ProviderId, TrackerTickets } from '@mesa/core';
import { useLayoutEffect, useRef, useState } from 'react';
import { useCall, useCommand } from '@/lib/calls/useCommand';

type Listed = { trackers: TrackerTickets[]; tickets: ListedTicket[] };

/**
 * The tickets `ask` lists in every tracker, a page of each, and `loadMore`, which adds the page
 * after to one tracker's, or asks again for what failed there. Reading again starts from the first.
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
  const now = useRef(first);
  useLayoutEffect(() => {
    now.current = first;
  }, [first]);
  // The first pages with those read after them; of another first read, it counts for nothing.
  const [grown, setGrown] = useState<{ of: Listed; all: Listed }>();
  const [reading, setReading] = useState<readonly ProviderId[]>([]);
  const all = first && grown?.of === first ? grown.all : first;
  const loadMore = async ({ tracker, next }: TrackerTickets) => {
    if (!first || !next) return;
    setReading((others) => [...others, tracker]);
    const page = await call('tickets.all', { ...ask, tracker, after: next });
    setReading((others) => others.filter((each) => each !== tracker));
    if (now.current !== first) return;
    setGrown((last) => {
      const had = last?.of === first ? last.all : first;
      const known = new Set(had.tickets.map((ticket) => ticket.id));
      const entry = page.ok
        ? page.data.trackers.find((each) => each.tracker === tracker)
        : { tracker, more: false, next, error: page.error.message };
      const added = page.ok ? page.data.tickets.filter((ticket) => !known.has(ticket.id)) : [];
      return {
        of: first,
        all: {
          trackers: had.trackers.map((each) => (each.tracker === tracker && entry) || each),
          tickets: [...had.tickets, ...added],
        },
      };
    });
  };
  return {
    trackers: all?.trackers,
    tickets: all?.tickets ?? [],
    error: list.error,
    busy: list.busy,
    read: first,
    refresh: list.refresh,
    reading,
    loadMore: (entry: TrackerTickets) => void loadMore(entry),
  };
}
