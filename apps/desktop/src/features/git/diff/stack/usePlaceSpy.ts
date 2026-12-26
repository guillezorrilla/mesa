import { useEffect, useEffectEvent } from 'react';
import type { DiffStackState } from './useDiffStack';

/** Tells the stack when its diff scrolls, and when a person, not a jump of its own, moves it. */
export function usePlaceSpy({ scroller, scrolled, freed }: DiffStackState) {
  const onScroll = useEffectEvent(() => scrolled());
  const onMove = useEffectEvent(() => freed());
  useEffect(() => {
    const at = scroller.current;
    if (!at) return;
    let frame = 0;
    const scroll = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => onScroll());
    };
    const move = () => onMove();
    const moves = ['wheel', 'pointerdown', 'keydown'] as const;
    at.addEventListener('scroll', scroll, { passive: true });
    for (const name of moves) at.addEventListener(name, move, { passive: true });
    return () => {
      cancelAnimationFrame(frame);
      at.removeEventListener('scroll', scroll);
      for (const name of moves) at.removeEventListener(name, move);
    };
  }, [scroller]);
}
