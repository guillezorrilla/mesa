import type { KeyboardEvent } from 'react';

const STEP: Record<string, (at: number, last: number) => number> = {
  ArrowDown: (at, last) => Math.min(at + 1, last),
  ArrowUp: (at) => Math.max(at - 1, 0),
  Home: () => 0,
  End: (_, last) => last,
};

/** Arrow, Home and End keys move focus from `row` among the `button[data-file-row]` of its tree. */
export function moveListFocus(event: KeyboardEvent, row: Element = event.currentTarget) {
  const buttons = [
    ...(row
      .closest('[role="tree"]')
      ?.querySelectorAll<HTMLButtonElement>('button[data-file-row]') ?? []),
  ];
  const at = buttons.indexOf(row as HTMLButtonElement);
  const step = STEP[event.key];
  if (at < 0 || !step) return;
  event.preventDefault();
  buttons[step(at, buttons.length - 1)]?.focus();
}
