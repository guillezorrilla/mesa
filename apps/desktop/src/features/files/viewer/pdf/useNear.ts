import { type RefObject, useEffect, useState } from 'react';

/** Whether `element` is on the screen now, or within a screen of it. */
export function useNear(element: RefObject<Element | null>) {
  const [near, setNear] = useState(false);
  useEffect(() => {
    if (!element.current) return;
    const observer = new IntersectionObserver(
      (entries) => setNear(entries.at(-1)?.isIntersecting ?? false),
      { root: element.current.closest('section'), rootMargin: '100%' },
    );
    observer.observe(element.current);
    return () => observer.disconnect();
  }, [element]);
  return near;
}
