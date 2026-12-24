import { type RefObject, useEffect, useState } from 'react';

/** Whether `element` was on the screen, or nearly, since it was drawn. */
export function useSeen(element: RefObject<Element | null>) {
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    const { current } = element;
    if (!current || seen) return;
    const observer = new IntersectionObserver(
      (entries) => entries.some((entry) => entry.isIntersecting) && setSeen(true),
      { rootMargin: '200px' },
    );
    observer.observe(current);
    return () => observer.disconnect();
  }, [element, seen]);
  return seen;
}
