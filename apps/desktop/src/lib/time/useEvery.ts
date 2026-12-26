import { useEffect, useEffectEvent } from 'react';

/** Runs `look` every `ms` while the component shows; never without `ms`. */
export function useEvery(look: () => unknown, ms: number | undefined) {
  const run = useEffectEvent(() => void look());
  useEffect(() => {
    if (!ms) return;
    const timer = window.setInterval(() => run(), ms);
    return () => window.clearInterval(timer);
  }, [ms]);
}
