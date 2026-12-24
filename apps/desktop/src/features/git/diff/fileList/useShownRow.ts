import { type RefObject, useEffect } from 'react';

/** Keeps the row of the file in view (`current`) in sight, and the focus on it while the list has it. */
export function useShownRow(list: RefObject<HTMLElement | null>, current: string | undefined) {
  // biome-ignore lint/correctness/useExhaustiveDependencies: another file in view moves the list.
  useEffect(() => {
    const at = list.current;
    const row = at?.querySelector<HTMLElement>('[aria-current="true"]');
    if (!at || !row) return;
    if (at.contains(document.activeElement)) row.focus({ preventScroll: true });
    const [box, own] = [at.getBoundingClientRect(), row.getBoundingClientRect()];
    if (own.top < box.top) at.scrollTop -= box.top - own.top;
    else if (own.bottom > box.bottom) at.scrollTop += own.bottom - box.bottom;
  }, [list, current]);
}
