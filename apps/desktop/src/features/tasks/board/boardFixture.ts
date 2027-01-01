import { act } from 'react';
import { pointer } from '@/lib/testing';
import type { tasks } from '../tasksFixture';

type ByTestId = Awaited<ReturnType<typeof tasks>>['byTestId'];
/** Lays the columns side by side, 100px each, and drags `id`'s card to the one named; `held` runs first. */
export async function drag(byTestId: ByTestId, id: string, to: string, held?: () => void) {
  const columnOf = (node?: HTMLElement) =>
    byTestId('board-column').findIndex((column) => column.contains(node ?? null));
  const rect = HTMLElement.prototype.getBoundingClientRect;
  HTMLElement.prototype.getBoundingClientRect = function (this: HTMLElement) {
    return new DOMRect(Math.max(columnOf(this), 0) * 100, 0, 100, 400);
  };
  try {
    const card = byTestId('board-card').find((each) => each.dataset.ticket === id) as HTMLElement;
    const from = columnOf(card) * 100 + 50;
    await pointer(card, 'pointerdown', { clientX: from, clientY: 50 });
    await pointer(document, 'pointermove', { clientX: from + 10, clientY: 50 });
    await act(() => new Promise<void>((done) => setTimeout(done, 50)));
    held?.();
    const at = byTestId('board-column').findIndex((each) => each.getAttribute('aria-label') === to);
    const x = at * 100 + 50;
    await pointer(document, 'pointermove', { clientX: x - 5, clientY: 50 });
    await pointer(document, 'pointermove', { clientX: x, clientY: 50 });
    await pointer(document, 'pointerup', { clientX: x, clientY: 50 });
    // dnd-kit swallows clicks for 50ms after a drop, so that the drop does not open its card.
    await act(() => new Promise<void>((done) => setTimeout(done, 50)));
  } finally {
    HTMLElement.prototype.getBoundingClientRect = rect;
  }
}
/** Each column's name and how many cards it has. */
export const counts = (byTestId: ByTestId) =>
  byTestId('board-column').map((column) => [
    column.getAttribute('aria-label'),
    column.querySelectorAll('[data-ticket]').length,
  ]);
