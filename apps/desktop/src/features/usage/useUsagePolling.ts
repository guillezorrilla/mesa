import { useEffect, useEffectEvent, useRef } from 'react';
import { useCall, useNewFailureAlert } from '@/lib/calls/useCommand';

/** How often a focused window asks again, and how old the last ask must be on return to the front. */
const EVERY_MS = 15 * 60_000;
const AGAIN_MS = 5 * 60_000;

/**
 * Asks the providers for the plan limits (ADR-0038, as orca does) only while the window is visible
 * and focused: once after start, every 15 minutes, and on return to the front when the last ask is
 * over 5 minutes old; `onPolled` reads the answers into every reader. `mesa usage limits --poll`
 * skips an agent switched off, backing off, or waiting for a sign-in.
 */
export function useUsagePolling(onPolled: () => Promise<void>) {
  const call = useCall();
  const alertNew = useNewFailureAlert('usage polling');
  const last = useRef(0);
  const polled = useEffectEvent(onPolled);
  useEffect(() => {
    const poll = () => {
      const active = document.visibilityState === 'visible' && document.hasFocus();
      if (!active || Date.now() - last.current < AGAIN_MS) return;
      last.current = Date.now();
      void call('usage.limitsPoll').then((done) => {
        alertNew(done.ok ? undefined : done.error);
        return polled();
      });
    };
    poll();
    const timer = window.setInterval(poll, EVERY_MS);
    window.addEventListener('focus', poll);
    document.addEventListener('visibilitychange', poll);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener('focus', poll);
      document.removeEventListener('visibilitychange', poll);
    };
  }, [call, alertNew]);
}
