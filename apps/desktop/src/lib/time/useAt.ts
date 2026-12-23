import { useEffect, useEffectEvent } from 'react';

/** A moment past the time, so what waited for it is over by Mesa's clock too. */
const PAST_MS = 500;

/** Runs `run` once just after the time `at` (ISO); never while there is none. */
export function useAt(at: string | undefined, run: () => unknown) {
  const due = useEffectEvent(run);
  useEffect(() => {
    if (!at) return;
    const wait = Math.max(0, Date.parse(at) - Date.now()) + PAST_MS;
    const timer = window.setTimeout(() => void due(), wait);
    return () => window.clearTimeout(timer);
  }, [at]);
}
