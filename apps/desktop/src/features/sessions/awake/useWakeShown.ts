import type { TreeRow } from '@mesa/core';
import { asleep } from '@mesa/core/browser';
import { useEffect, useEffectEvent, useRef } from 'react';

/**
 * Wakes the shown session when it sleeps (CONTEXT.md, Sleeping session), once per sleep, so
 * opening it is enough: its terminal attaches when the look after the wake shows it awake.
 */
export function useWakeShown(row: TreeRow | undefined, wake: (id: string) => unknown) {
  const woken = useRef<string | undefined>(undefined);
  // Retired checks and closed chats stay readable without starting an agent.
  const kept = row?.managed && (row.sleeping?.closed || (row.bot && row.automation));
  const sleep = row?.managed && !kept && asleep(row) ? `${row.id}@${row.sleeping?.at}` : undefined;
  const wakeNow = useEffectEvent(wake);
  useEffect(() => {
    if (!sleep || !row || woken.current === sleep) return;
    woken.current = sleep;
    void wakeNow(row.id);
  }, [sleep, row]);
}
