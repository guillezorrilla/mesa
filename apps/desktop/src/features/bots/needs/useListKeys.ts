import { type FocusEvent, type KeyboardEvent, useEffect, useRef } from 'react';
import { moveAmong } from '@/lib/keyboard/moveAmong';

const CONTROLS = 'button:not(:disabled), input, textarea, select, a[href]';

/**
 * The keys of a list whose rows hold controls: the arrows move among the rows, Enter goes to the first
 * answer of one and Escape back to the row. When the focused row leaves, as its answer was given, the one
 * in its place has the focus. `rows` says which there are.
 */
export function useListKeys(rows: string) {
  const list = useRef<HTMLOListElement>(null);
  /** The place of the row that has the focus. */
  const at = useRef<number>(undefined);
  const all = () => [...(list.current?.children ?? [])] as HTMLElement[];
  // biome-ignore lint/correctness/useExhaustiveDependencies: a row that left is what moves the focus.
  useEffect(() => {
    if (at.current === undefined || document.activeElement !== document.body) return;
    const left = all();
    left[Math.min(at.current, left.length - 1)]?.focus();
  }, [rows]);
  return {
    ref: list,
    onFocus: (event: FocusEvent<HTMLOListElement>) => {
      at.current = all().findIndex((row) => row.contains(event.target));
    },
    onBlur: (event: FocusEvent<HTMLOListElement>) => {
      // To nothing when its row was taken away, and then the focus stays in the list.
      if (event.relatedTarget && !event.currentTarget.contains(event.relatedTarget))
        at.current = undefined;
    },
    onKeyDown: (event: KeyboardEvent<HTMLOListElement>) => {
      const target = event.target as HTMLElement;
      const row = all().find((each) => each.contains(target));
      if (!row || event.defaultPrevented) return;
      if (target !== row) {
        if (event.key !== 'Escape') return;
        event.stopPropagation();
        row.focus();
      } else if (!moveAmong(event, all(), row) && event.key === 'Enter') {
        event.preventDefault();
        const answers = row.querySelector('[data-testid="need-card"] > div') ?? row;
        (answers.querySelector(CONTROLS) as HTMLElement | null)?.focus();
      }
    },
  };
}
