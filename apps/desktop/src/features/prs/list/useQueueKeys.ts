import { type RefObject, useEffect, useEffectEvent, useRef } from 'react';
import { typing } from '@/lib/keyboard/typing';
import { useModalOpen } from '@/lib/window/useModalOpen';

const STEPS: Record<string, number> = { j: 1, k: -1 };

const OPENER = 'data-queue-row';
/** Marks what opens a row, which the keys move among; Enter is the button's own. */
export const ROW_OPENER = { [OPENER]: '' };

/**
 * The queue's keys while it shows and nothing is typed or open over it: J and K move the focus
 * between the rows of the returned list, and slash goes to `filter`.
 */
export function useQueueKeys(filter: RefObject<HTMLInputElement | null>) {
  const list = useRef<HTMLDivElement>(null);
  const modal = useModalOpen();
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if (modal || event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey) return;
    if (typing(event.target)) return;
    if (event.key === '/') {
      event.preventDefault();
      filter.current?.focus();
      return;
    }
    const step = STEPS[event.key.toLowerCase()];
    const rows = [...(list.current?.querySelectorAll<HTMLElement>(`[${OPENER}]`) ?? [])];
    if (!step || rows.length === 0) return;
    event.preventDefault();
    // From a row's own button too; from anywhere else, either key goes to the first row.
    const at = rows.findIndex((row) => row.closest('tr')?.contains(document.activeElement));
    rows[Math.min(Math.max(at + step, 0), rows.length - 1)]?.focus();
  });
  useEffect(() => {
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);
  return list;
}
