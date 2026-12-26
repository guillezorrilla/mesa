import type { TreeRow } from '@mesa/core';
import { useEffect, useState } from 'react';
import { readKept, writeKept } from '@/lib/keptValue';

type Seen = { since: string; ids: string[] };

const readSeen = (key: string): Seen | undefined => {
  try {
    const seen = JSON.parse(readKept(key) ?? '') as Partial<Seen>;
    if (typeof seen.since === 'string' && Array.isArray(seen.ids)) return seen as Seen;
  } catch {}
  return undefined;
};

const keep = (key: string, seen: Seen) => writeKept(key, JSON.stringify(seen));
const fresh = (): Seen => ({ since: new Date().toISOString(), ids: [] });

/** A session the person started: no bot, automation or other session did. */
export const ownSession = (row: TreeRow | undefined) =>
  row?.managed && !row.bot && !row.parent && !row.automation ? row : undefined;

/**
 * Whether the person has opened `enough` new sessions since Mesa first looked, `row` now among
 * them, counted on this Mac under `key`: when a one-time tip is due.
 */
export function useNewSessions(key: string, enough: number, row: TreeRow | undefined) {
  const own = ownSession(row);
  const [id, startedAt] = [own?.id, own?.startedAt];
  const [due, setDue] = useState(false);
  useEffect(() => {
    const seen = readSeen(key) ?? fresh();
    if (id && startedAt && startedAt > seen.since && !seen.ids.includes(id))
      if (seen.ids.length < enough) seen.ids.push(id);
    keep(key, seen);
    setDue(seen.ids.length >= enough);
  }, [key, enough, id, startedAt]);
  return due;
}
