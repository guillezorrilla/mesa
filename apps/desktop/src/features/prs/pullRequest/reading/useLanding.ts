import { useEffect, useEffectEvent } from 'react';

/**
 * Goes the opener's `way`, once: where the changes stop being read, whether they came or not, and
 * there is one, as the copy kept from an earlier visit may not have its answer or finding yet. A
 * reader who has gone somewhere already stays there.
 */
export function useLanding(way: (() => void) | undefined, isRead: boolean, hasGone: () => boolean) {
  const ready = Boolean(way) && isRead;
  const land = useEffectEvent(() => {
    if (!hasGone()) way?.();
  });
  useEffect(() => {
    if (!ready) return;
    const frame = requestAnimationFrame(() => land());
    return () => cancelAnimationFrame(frame);
  }, [ready]);
}
