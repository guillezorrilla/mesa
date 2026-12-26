import type { KeyboardEvent } from 'react';
import { moveAmong } from '@/lib/keyboard/moveAmong';

/** Arrow, Home and End keys move focus from `row` among the `button[data-file-row]` of its tree. */
export function moveListFocus(event: KeyboardEvent, row: Element) {
  const tree = row.closest('[role="tree"]');
  if (tree) moveAmong(event, [...tree.querySelectorAll<HTMLElement>('button[data-file-row]')], row);
}
