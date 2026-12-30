import { type RefObject, useEffect, useState } from 'react';
import { useOwnWindow } from './side/SideContext';

/** Whether `element` has come within `margin` pixels of what its scroller shows, and stays so once it has. */
export function useNear(element: RefObject<Element | null>, margin: number, start = false) {
  const [near, setNear] = useState(start);
  const { IntersectionObserver } = useOwnWindow();
  useEffect(() => {
    const seen = element.current;
    if (near || !seen) return;
    const observer = new IntersectionObserver(
      (entries) => entries.some((entry) => entry.isIntersecting) && setNear(true),
      // Only a scroller given as the root counts the margin.
      { root: seen.closest('[data-scroller]'), rootMargin: `${margin}px` },
    );
    observer.observe(seen);
    return () => observer.disconnect();
  }, [element, margin, near, IntersectionObserver]);
  return near;
}
