import type { KeyboardEvent } from 'react';

const STEP: Record<string, (at: number, last: number) => number> = {
  ArrowDown: (at, last) => Math.min(at + 1, last),
  ArrowUp: (at) => Math.max(at - 1, 0),
  Home: () => 0,
  End: (_, last) => last,
};

/** What makes a button a row of the list: `file` is the file's key, none for a folder. */
export const treeRow = (file?: string) => ({ 'data-tree-row': file ?? '' });

/**
 * The keys of a list of changed files: the arrows, Home and End move between its rows, Right and
 * Left open and close a folder, and Enter on a file is `onEnter`, where a click shows its diff.
 */
export function treeKeys(
  event: KeyboardEvent<HTMLElement>,
  onEnter?: (file: string, event: KeyboardEvent) => void,
) {
  const rows = [...event.currentTarget.querySelectorAll<HTMLElement>('[data-tree-row]')];
  const row = rows.find((each) => each === event.target);
  if (!row) return;
  const step = STEP[event.key];
  const expanded = row.getAttribute('aria-expanded');
  const file = row.dataset.treeRow;
  if (step) rows[step(rows.indexOf(row), rows.length - 1)]?.focus();
  else if (
    (event.key === 'ArrowRight' && expanded === 'false') ||
    (event.key === 'ArrowLeft' && expanded === 'true')
  )
    row.click();
  else if (event.key === 'Enter' && file && onEnter) onEnter(file, event);
  else return;
  event.preventDefault();
}
