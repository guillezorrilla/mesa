import { useEffect } from 'react';

/** Runs `look` every `ms` while the component shows; never without `ms`. */
export function useEvery(look: () => unknown, ms: number | undefined) {
  useEffect(() => {
    if (!ms) return;
    const timer = window.setInterval(() => void look(), ms);
    return () => window.clearInterval(timer);
  }, [look, ms]);
}
