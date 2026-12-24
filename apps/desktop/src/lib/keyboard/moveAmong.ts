import type { KeyboardEvent } from 'react';

const STEP: Record<string, (at: number, last: number) => number> = {
  ArrowDown: (at, last) => Math.min(at + 1, last),
  ArrowUp: (at) => Math.max(at - 1, 0),
  Home: () => 0,
  End: (_, last) => last,
};

/** Arrow, Home and End keys move the focus from `row` among `rows`; whether the key was one of them. */
export function moveAmong(event: KeyboardEvent, rows: readonly Element[], row: Element) {
  const at = rows.indexOf(row);
  const step = STEP[event.key];
  if (at < 0 || !step) return false;
  event.preventDefault();
  (rows[step(at, rows.length - 1)] as HTMLElement | undefined)?.focus();
  return true;
}
