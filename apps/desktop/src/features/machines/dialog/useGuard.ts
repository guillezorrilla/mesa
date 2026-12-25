import { type FormEvent, useCallback, useRef, useState } from 'react';
import { useToast } from '@/components/status/Toast';

/**
 * Keeps the machine window from closing by a slip: while something in it needs the person, Escape and a click
 * outside do nothing, and the X asks first, as does what goes to another page. What goes on without the window
 * is said as it closes.
 */
export function useGuard(onClose: () => void) {
  const toast = useToast();
  const holds = useRef(new Set<{ asks: boolean; line: string }>());
  const typed = useRef(new Set<HTMLInputElement>());
  /** What the person pressed that ends what runs, while they are asked about it. */
  const [asked, setAsked] = useState<{ go: () => void }>();
  const hold = useCallback((kind: 'asks' | 'goes-on', line: string) => {
    const own = { asks: kind === 'asks', line };
    holds.current.add(own);
    return () => void holds.current.delete(own);
  }, []);
  const needed = () =>
    [...holds.current].some(({ asks }) => asks) ||
    [...typed.current].some((field) => field.isConnected && field.value.trim() !== '');
  const first = (go: () => void) => (needed() ? setAsked({ go }) : go());
  const leave = () => {
    for (const { asks, line } of holds.current) if (!asks) toast(line, 'confirmation');
    onClose();
  };
  return {
    hold,
    first,
    asking: !!asked,
    close: () => first(leave),
    keep: () => setAsked(undefined),
    stop: () => {
      // The yes is for all of it: nothing asks again on the way.
      for (const own of holds.current) if (own.asks) holds.current.delete(own);
      typed.current.clear();
      setAsked(undefined);
      asked?.go();
    },
    /** For Escape and a click outside. */
    onSlip: (event: Event) => {
      if (needed()) event.preventDefault();
    },
    /** Remembers the fields that something was typed in. */
    onInput: ({ target }: FormEvent) => {
      if (target instanceof HTMLInputElement) typed.current.add(target);
    },
  };
}
