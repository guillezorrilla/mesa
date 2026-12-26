import { useEffect, useEffectEvent, useRef } from 'react';

/**
 * Goes the opener's `way`, once: where the changes stop being read, whether they came or not, and
 * there is one, as the copy kept from an earlier visit may not have its answer or finding yet. A
 * reader who has gone somewhere already stays there, also when a kept screen is shown again.
 */
export function useLanding(way: (() => void) | undefined, isRead: boolean, hasGone: () => boolean) {
  const ready = Boolean(way) && isRead;
  const landed = useRef(false);
  const land = useEffectEvent(() => {
    if (landed.current) return;
    landed.current = true;
    if (!hasGone()) way?.();
  });
  useEffect(() => {
    if (!ready) return;
    const frame = requestAnimationFrame(() => land());
    return () => cancelAnimationFrame(frame);
  }, [ready]);
}
