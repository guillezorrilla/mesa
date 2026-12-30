import { type RefObject, useEffect, useState } from 'react';
import { useSidePlace } from './side/SideContext';

type Size = { width: number; height: number };

/** The size `element` is drawn at, in whole pixels, `initial` until it is first measured. */
export function useElementSize(element: RefObject<HTMLElement | null>, initial: Size): Size {
  const [size, setSize] = useState(initial);
  // An observer hears only the window it was made in.
  const { ResizeObserver } = useSidePlace()?.window?.document.defaultView ?? window;
  useEffect(() => {
    const seen = element.current;
    if (!seen || typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(([entry]) => {
      if (!entry) return;
      const width = Math.round(entry.contentRect.width);
      const height = Math.round(entry.contentRect.height);
      setSize((was) => (was.width === width && was.height === height ? was : { width, height }));
    });
    observer.observe(seen);
    return () => observer.disconnect();
  }, [element, ResizeObserver]);
  return size;
}

/** The width `element` is drawn at, in whole pixels, `initial` until it is first measured. */
export const useElementWidth = (element: RefObject<HTMLElement | null>, initial: number): number =>
  useElementSize(element, { width: initial, height: 0 }).width;
