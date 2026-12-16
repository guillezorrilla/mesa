import { useEffect } from 'react';

/** Runs `look` every `ms` while the component shows. */
export function useEvery(look: () => unknown, ms: number) {
  useEffect(() => {
    const timer = window.setInterval(() => void look(), ms);
    return () => window.clearInterval(timer);
  }, [look, ms]);
}
