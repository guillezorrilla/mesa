import type { TreeRow } from '@mesa/core';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { useAt } from '@/lib/time/useAt';

/** How often the app types Mesa's news into idle sessions while nothing else asks it to. */
export const IDLE_DELIVERY_INTERVAL_MS = 60_000;

/**
 * The passes that type Mesa's own news into idle sessions: PR events, child reports, and
 * "Continue." to a session whose usage limit has reset.
 */
export type IdleDeliveryCommand =
  | 'prEvents.deliver'
  | 'reports.deliver'
  | 'sessions.continueLimited';

/**
 * Runs each of `commands` (those the profile turned on) on an interval, whenever a session goes
 * idle, and as the next held child report's hold ends, one pass at a time. Core decides which
 * sessions take what; a failed pass is quiet, and the next one tries again.
 */
export function useIdleDelivery(
  commands: readonly IdleDeliveryCommand[],
  sessions: readonly TreeRow[],
) {
  const call = useCall();
  const busy = useRef(false);
  const [holdEnds, setHoldEnds] = useState<string>();
  const deliver = async () => {
    if (busy.current) return;
    busy.current = true;
    try {
      for (const command of commands) {
        const result = await call(command).catch(() => undefined);
        if (result?.ok && 'held' in result.data)
          setHoldEnds(result.data.held.flatMap((report) => report.heldUntil ?? []).sort()[0]);
      }
    } finally {
      busy.current = false;
    }
  };
  const deliverNow = useEffectEvent(deliver);
  const enabled = commands.join(' ');
  useEffect(() => {
    if (!enabled) return;
    void deliverNow();
    const timer = window.setInterval(() => void deliverNow(), IDLE_DELIVERY_INTERVAL_MS);
    return () => window.clearInterval(timer);
  }, [enabled]);
  useAt(enabled ? holdEnds : undefined, deliver);
  const idle = sessions
    .filter((row) => row.lastState.state === 'idle')
    .map((row) => row.id)
    .sort()
    .join(' ');
  const wasIdle = useRef(new Set<string>());
  useEffect(() => {
    const now = new Set(idle ? idle.split(' ') : []);
    const wentIdle = [...now].some((id) => !wasIdle.current.has(id));
    wasIdle.current = now;
    if (enabled && wentIdle) void deliverNow();
  }, [enabled, idle]);
}
