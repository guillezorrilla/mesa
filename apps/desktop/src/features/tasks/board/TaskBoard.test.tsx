// @vitest-environment happy-dom
import { act } from 'react';
import { afterAll, beforeEach, expect, test } from 'vitest';
import {
  click,
  envelope,
  failure,
  fakeBridge,
  focusBack,
  pointer,
  radio,
  renderWithMesa,
} from '@/lib/testing';
import { entry, tasks, ticket } from '../tasksFixture';

beforeEach(() => localStorage.clear());

type ByTestId = Awaited<ReturnType<typeof tasks>>['byTestId'];
/** Lays the columns side by side, 100px each, and drags `id`'s card to the one named; `held` runs first. */
async function drag(byTestId: ByTestId, id: string, to: string, held?: () => void) {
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
const counts = (byTestId: ByTestId) =>
  byTestId('board-column').map((column) => [
    column.getAttribute('aria-label'),
    column.querySelectorAll('[data-ticket]').length,
  ]);

// The last board goes before its page does, and the timer of its search with it.
afterAll(async () => void (await renderWithMesa(null, fakeBridge().bridge)));

test('on the board a card dragged to another status moves its ticket, one its tracker refuses goes back, and the open ticket moves from its Status menu', async () => {
  const moved: string[] = [];
  const { byTestId, words, label } = await tasks({
    'tickets statuses': () =>
      envelope({
        key: 'HBR-2',
        status: 'To Do',
        statuses: [
          { name: 'Blocked', category: 'indeterminate' },
          { name: 'In Review', category: 'indeterminate' },
        ],
      }),
    'tickets move': (args) => {
      moved.push(String(args.at(-1)));
      return args.at(-1) === 'Blocked'
        ? failure('HBR-2 cannot move to Blocked now', 'usage')
        : envelope({ key: 'HBR-2', moved: true, status: 'In Review', receipt: null });
    },
  });
  await click(radio('Board'));
  const columns = () =>
    byTestId('board-column').map((column) => {
      const cards = [...column.querySelectorAll<HTMLElement>('[data-ticket]')];
      return [column.getAttribute('aria-label'), ...cards.map((card) => card.dataset.ticket)];
    });
  const start = [
    ['To Do', 'jira:HBR-2', 'linear:FRN-27'],
    ['In Progress'],
    ['In Review', 'jira:HBR-1'],
    ['Done'],
  ];
  expect(columns()).toEqual(start);
  const card = () => byTestId('board-card').find((each) => each.dataset.ticket === 'jira:HBR-2');
  const held = () =>
    // Held, it shows where else it can go.
    expect(columns().map(([name]) => name)).toEqual([
      'To Do',
      'In Progress',
      'In Review',
      'Done',
      'Blocked',
    ]);
  await drag(byTestId, 'jira:HBR-2', 'Blocked', held);
  expect(moved).toEqual(['Blocked']);
  expect(columns()).toEqual(start);
  expect(document.body.textContent).toContain('HBR-2 cannot move to Blocked now');
  await drag(byTestId, 'jira:HBR-2', 'In Review', held);
  expect(words()).toContain('tickets move -- jira:HBR-2 In Review');

  expect(columns()).toEqual([
    ['To Do', 'linear:FRN-27'],
    ['In Progress'],
    ['In Review', 'jira:HBR-1', 'jira:HBR-2'],
    ['Done'],
  ]);

  await click(card());
  expect(byTestId('task-panel')).toHaveLength(1);
  await click(byTestId('ticket-status')[0]);
  const choice = [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')];
  expect(choice.map((each) => each.textContent)).toEqual(['In Review', 'Blocked']);
  await click(choice[1]);
  await focusBack();
  // Refused, it stays, and focus is back on the menu's button.
  expect(byTestId('ticket-status')[0]?.textContent).toBe('In Review');
  expect(document.activeElement).toBe(byTestId('ticket-status')[0]);
  expect(moved).toEqual(['Blocked', 'In Review', 'Blocked']);
  expect(label('Layout')?.textContent).toBe('ListBoard');
});

test("a card dropped on a column two trackers share moves to its own tracker's status, also before its statuses are read", async () => {
  let answer = () => {};
  const { byTestId, words } = await tasks({
    tickets: () =>
      envelope({
        trackers: [entry('jira'), entry('linear')],
        tickets: [
          ticket('jira', 'HBR-2', 'Berth list drops the last row'),
          ticket('linear', 'FRN-27', 'Changelog page', {
            status: 'In Progress',
            category: 'indeterminate',
          }),
        ],
      }),
    'tickets statuses': () =>
      new Promise((done) => {
        answer = () =>
          done(
            envelope({
              key: 'FRN-27',
              status: 'In Progress',
              statuses: [{ name: 'Todo', category: 'new' }],
            }),
          );
      }),
    'tickets move': () => envelope({ key: 'FRN-27', moved: true, status: 'Todo', receipt: null }),
  });
  await click(radio('Board'));
  expect(counts(byTestId)).toEqual([
    ['To Do', 1],
    ['In Progress', 1],
    ['Done', 0],
  ]);
  await drag(byTestId, 'linear:FRN-27', 'To Do');
  const moved = [
    ['To Do', 2],
    ['In Progress', 0],
    ['Done', 0],
  ];
  // The card is there at once; the move waits for its tracker's own name.
  expect(counts(byTestId)).toEqual(moved);
  expect(words().filter((line) => line.startsWith('tickets move'))).toEqual([]);
  await act(async () => answer());
  expect(words()).toContain('tickets move -- linear:FRN-27 Todo');
  expect(counts(byTestId)).toEqual(moved);
});

test("a card dropped on an empty Done takes its own tracker's status for it, and a column its tracker has no status for dims", async () => {
  const { byTestId, words } = await tasks({
    tickets: () =>
      envelope({
        trackers: [entry('github')],
        tickets: [ticket('github', 'tide/cove#4', 'Gulls on the log', { status: 'Open' })],
      }),
    'tickets statuses': () =>
      envelope({
        key: 'tide/cove#4',
        status: 'Open',
        statuses: [{ name: 'Closed', category: 'done' }],
      }),
    'tickets move': () =>
      envelope({ key: 'tide/cove#4', moved: true, status: 'Closed', receipt: null }),
  });
  await click(radio('Board'));
  const all = [
    ['Open', 1],
    ['To Do', 0],
    ['In Progress', 0],
    ['Done', 0],
  ];
  expect(counts(byTestId)).toEqual(all);
  const held = () => {
    // Done stands for Closed, so Closed has no second column.
    expect(counts(byTestId)).toEqual(all);
    const dimmed = byTestId('board-column').filter((column) => column.dataset.dimmed);
    expect(dimmed.map((column) => column.getAttribute('aria-label'))).toEqual([
      'To Do',
      'In Progress',
    ]);
  };
  await drag(byTestId, 'github:tide/cove#4', 'To Do', held);
  expect(words().filter((line) => line.startsWith('tickets move'))).toEqual([]);
  await drag(byTestId, 'github:tide/cove#4', 'Done', held);
  expect(words()).toContain('tickets move -- github:tide/cove#4 Closed');
});
