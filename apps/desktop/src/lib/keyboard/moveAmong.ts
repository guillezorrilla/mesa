import type { KeyboardEvent } from 'react';

type Step = (at: number, last: number) => number;
const next: Step = (at, last) => Math.min(at + 1, last);
const before: Step = (at) => Math.max(at - 1, 0);
const ENDS: Record<string, Step> = { Home: () => 0, End: (_, last) => last };
const DOWN: typeof ENDS = { ...ENDS, ArrowDown: next, ArrowUp: before };
const ACROSS: typeof ENDS = { ...ENDS, ArrowRight: next, ArrowLeft: before };

/**
 * Arrow, Home and End keys move the focus from `row` among `rows`, one under the other or `across`;
 * whether the key was one of them.
 */
export function moveAmong(
  event: KeyboardEvent,
  rows: readonly Element[],
  row: Element,
  across = false,
) {
  const at = rows.indexOf(row);
  const step = (across ? ACROSS : DOWN)[event.key];
  if (at < 0 || !step) return false;
  event.preventDefault();
  (rows[step(at, rows.length - 1)] as HTMLElement | undefined)?.focus();
  return true;
}
