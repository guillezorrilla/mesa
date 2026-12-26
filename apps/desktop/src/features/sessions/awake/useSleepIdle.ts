import { useEffect, useEffectEvent } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { useWindowFocused } from '@/lib/window/useWindowFocused';
import type { WorkspaceView } from '@/lib/window/workspaceView';

/** How often the app asks which sessions may sleep. */
export const SLEEP_PASS_MS = 60_000;

/**
 * While `sessions.sleepAfterMinutes` or `sessions.workerSleepMinutes` is on, runs the sleep pass
 * (mesa sleep) now and every minute: finished, read sessions and workers that reported go to
 * sleep, the one shown in a focused window kept awake, as Unread reads it. A failed pass is quiet;
 * the next one tries again.
 */
export function useSleepIdle(
  view: WorkspaceView,
  afterMinutes: number | undefined,
  workerMinutes: number | undefined,
) {
  const call = useCall();
  const focused = useWindowFocused();
  const shown = focused && view.kind === 'session' ? view.id : undefined;
  const pass = useEffectEvent(
    () => void call('sessions.sleep', shown ? { shown } : {}).catch(() => undefined),
  );
  const on = Boolean(afterMinutes || workerMinutes);
  useEffect(() => {
    if (!on) return;
    pass();
    const timer = window.setInterval(() => pass(), SLEEP_PASS_MS);
    return () => window.clearInterval(timer);
  }, [on]);
}
