import type { ListedTicket, TicketChange } from '@mesa/core';
import { useState } from 'react';
import { useCall, useCommand } from '@/lib/calls/useCommand';

/** The pages read after the first, which said `of` reads them. */
type Older = { of: string; changes: TicketChange[]; next: string | null; error?: string };

/** What changed on a ticket, newest first, and `loadOlder`, which adds the page before. */
export function useTicketActivity({ id, site }: ListedTicket) {
  const first = useCommand('tickets.activity', { id, site });
  const call = useCall();
  const [kept, setKept] = useState<Older>();
  const [reading, setReading] = useState(false);
  const of = first.data?.next;
  // A newer first page that ends elsewhere would leave a gap before the pages read under the last.
  const older = kept && kept.of === of ? kept : undefined;
  const next = older ? older.next : of;
  const loadOlder = async () => {
    if (!of || !next) return;
    setReading(true);
    const page = await call('tickets.activity', { id, site, after: next });
    setReading(false);
    const had = older ?? { of, changes: [], next };
    setKept(
      page.ok
        ? { of, changes: [...had.changes, ...page.data.changes], next: page.data.next }
        : { ...had, error: page.error.message },
    );
  };
  return {
    changes: first.data && [...first.data.changes, ...(older?.changes ?? [])],
    note: first.data?.note,
    failed: first.error?.message,
    refresh: () => void first.refresh(),
    more: Boolean(next),
    reading,
    olderFailed: older?.error,
    loadOlder: () => void loadOlder(),
  };
}
