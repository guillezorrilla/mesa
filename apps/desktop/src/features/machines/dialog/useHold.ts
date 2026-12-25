import { createContext, use, useEffect } from 'react';

/** `asks`: it needs the person and would end with the window. `goes-on`: it does not need the window. */
type Hold = 'asks' | 'goes-on';

/** What keeps the machine window (useGuard). */
export const HoldContext = createContext<{
  /** Puts down what runs, with what is said of it when the window closes; gives what takes it back. */
  hold: (hold: Hold, line: string) => () => void;
  /** Does what leaves the page, after a question while something there needs the person. */
  first: (go: () => void) => void;
}>({ hold: () => () => {}, first: (go) => go() });

/** Tells the machine window that something runs while `hold` is set. */
export function useHold(hold: Hold | false | undefined, line = '') {
  const { hold: put } = use(HoldContext);
  useEffect(() => (hold ? put(hold, line) : undefined), [put, hold, line]);
}
