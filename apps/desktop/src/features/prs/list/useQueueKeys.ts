import { type RefObject, useRef } from 'react';
import { useScreenKeys } from '@/lib/keyboard/useScreenKeys';

const OPENER = 'data-queue-row';
/** Marks what opens a row, which the keys move among; Enter is the button's own. */
export const ROW_OPENER = { [OPENER]: '' };

/**
 * The queue's keys while it shows and nothing is typed or open over it: J and K move the focus
 * between the rows of the returned list, and slash goes to `filter`.
 */
export function useQueueKeys(filter: RefObject<HTMLInputElement | null>) {
  const list = useRef<HTMLDivElement>(null);
  const move = (step: 1 | -1) => {
    const rows = [...(list.current?.querySelectorAll<HTMLElement>(`[${OPENER}]`) ?? [])];
    // From a row's own button too; from anywhere else, either key goes to the first row.
    const at = rows.findIndex((row) => row.closest('tr')?.contains(document.activeElement));
    rows[Math.min(Math.max(at + step, 0), rows.length - 1)]?.focus();
  };
  useScreenKeys({ j: () => move(1), k: () => move(-1), '/': () => filter.current?.focus() });
  return list;
}
