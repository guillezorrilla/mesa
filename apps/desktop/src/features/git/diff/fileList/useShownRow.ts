import { type RefObject, useEffect, useRef } from 'react';

/** Keeps the row of the file in view (`current`) in sight, and the focus on it while the list has it. */
export function useShownRow(listRef: RefObject<HTMLElement | null>, current: string | undefined) {
  // The file last sought: a kept screen shown again leaves the list where it was.
  const sought = useRef<string>(undefined);
  useEffect(() => {
    if (sought.current === current) return;
    sought.current = current;
    const at = listRef.current;
    const row = at?.querySelector<HTMLElement>('[aria-current="true"]');
    if (!at || !row) return;
    if (at.contains(document.activeElement)) row.focus({ preventScroll: true });
    const [box, own] = [at.getBoundingClientRect(), row.getBoundingClientRect()];
    if (own.top < box.top) at.scrollTop -= box.top - own.top;
    else if (own.bottom > box.bottom) at.scrollTop += own.bottom - box.bottom;
  }, [listRef, current]);
}
