import { type KeyboardEvent, useState } from 'react';
import { useResetState } from '@/lib/useResetState';

/**
 * The keys of a menu above the composer, whose field keeps focus: the arrows move over `items`,
 * Enter or Tab picks the highlighted one, Esc closes until the text changes. `query` is what is
 * looked for, undefined while the menu is closed; `pick` puts an item in the text and returns it.
 */
export function useMenuKeys<T>(menu: {
  items: readonly T[];
  /** Keep explanatory rows visible even if none can be picked. */
  hasDisabled?: boolean;
  query: string | undefined;
  onDismiss?: (text: string) => void;
  text: string;
  /** The text already holds `item`: Enter sends it. */
  completed?: (item: T) => boolean;
  pick: (item: T) => string;
}) {
  const { items, query, text } = menu;
  // A new query starts at the top.
  const [index, setIndex] = useResetState(0, query);
  const [dismissed, setDismissed] = useState<string>();
  const dismiss = menu.onDismiss ?? setDismissed;
  const open =
    query !== undefined && dismissed !== text && (items.length > 0 || !!menu.hasDisabled);
  const active = open ? items[Math.min(index, items.length - 1)] : undefined;
  const pick = (item: T) => {
    // The completed text still matches itself: keep the menu shut until the person types again.
    dismiss(menu.pick(item));
    setIndex(0);
  };
  const onKeyDown = (e: KeyboardEvent): boolean => {
    if (!open || (active && menu.completed?.(active) && e.key !== 'Escape')) return false;
    if (!active && e.key !== 'Escape') {
      if (e.shiftKey || (e.key !== 'Enter' && e.key !== 'Tab')) return false;
      e.preventDefault();
      return true;
    }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      const step = e.key === 'ArrowDown' ? 1 : items.length - 1;
      setIndex((i) => (Math.min(i, items.length - 1) + step) % items.length);
    } else if ((e.key === 'Enter' || e.key === 'Tab') && !e.shiftKey && active) pick(active);
    else if (e.key === 'Escape') dismiss(text);
    else return false;
    e.preventDefault();
    return true;
  };
  return { open, active, pick, onKeyDown };
}
