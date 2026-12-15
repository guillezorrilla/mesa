import { useEffect, useRef } from 'react';
import { useCall } from '@/lib/useCommand';
import { useWindowFocused } from '@/lib/useWindowFocused';
import type { WorkspaceView } from '@/lib/workspaceView';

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
  const shown = useRef<string | undefined>(undefined);
  shown.current = focused && view.kind === 'session' ? view.id : undefined;
  const on = Boolean(afterMinutes || workerMinutes);
  useEffect(() => {
    if (!on) return;
    const pass = () =>
      void call('sessions.sleep', shown.current ? { shown: shown.current } : {}).catch(
        () => undefined,
      );
    pass();
    const timer = window.setInterval(pass, SLEEP_PASS_MS);
    return () => window.clearInterval(timer);
  }, [on, call]);
}
