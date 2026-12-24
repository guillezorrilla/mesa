// @vitest-environment happy-dom
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, failure, focusBack, pointer, radio } from '@/lib/testing';
import { entry, tasks, ticket } from '../tasksFixture';

beforeEach(() => localStorage.clear());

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
    ['In Review', 'jira:HBR-1'],
  ];
  expect(columns()).toEqual(start);
  const card = () => byTestId('board-card').find((each) => each.dataset.ticket === 'jira:HBR-2');
  /** Lays the columns side by side, 100px each, and drags HBR-2 to the one named. */
  const drag = async (to: string) => {
    HTMLElement.prototype.getBoundingClientRect = function (this: HTMLElement) {
      const at = byTestId('board-column').findIndex((column) => column.contains(this));
      return new DOMRect(Math.max(at, 0) * 100, 0, 100, 400);
    };
    await pointer(card() as HTMLElement, 'pointerdown', { clientX: 50, clientY: 50 });
    await pointer(document, 'pointermove', { clientX: 60, clientY: 50 });
    await act(async () => {
      await new Promise((done) => setTimeout(done, 50));
    });
    // Held, it shows where else it can go.
    expect(columns().map(([name]) => name)).toEqual(['To Do', 'In Review', 'Blocked']);
    const x = columns().findIndex(([name]) => name === to) * 100 + 50;
    await pointer(document, 'pointermove', { clientX: x - 5, clientY: 50 });
    await pointer(document, 'pointermove', { clientX: x, clientY: 50 });
    await pointer(document, 'pointerup', { clientX: x, clientY: 50 });
    // dnd-kit swallows clicks for 50ms after a drop, so that the drop does not open its card.
    await act(() => new Promise<void>((done) => setTimeout(done, 50)));
  };
  const rect = HTMLElement.prototype.getBoundingClientRect;
  try {
    await drag('Blocked');
    expect(moved).toEqual(['Blocked']);
    expect(columns()).toEqual(start);
    expect(document.body.textContent).toContain('HBR-2 cannot move to Blocked now');
    await drag('In Review');
  } finally {
    HTMLElement.prototype.getBoundingClientRect = rect;
  }
  expect(words()).toContain('tickets move -- jira:HBR-2 In Review');

  expect(columns()).toEqual([
    ['To Do', 'linear:FRN-27'],
    ['In Review', 'jira:HBR-1', 'jira:HBR-2'],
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
  const columns = () =>
    byTestId('board-column').map((column) => [
      column.getAttribute('aria-label'),
      column.querySelectorAll('[data-ticket]').length,
    ]);
  expect(columns()).toEqual([
    ['To Do', 1],
    ['In Progress', 1],
  ]);
  const card = byTestId('board-card').find((each) => each.dataset.ticket === 'linear:FRN-27');
  const rect = HTMLElement.prototype.getBoundingClientRect;
  HTMLElement.prototype.getBoundingClientRect = function (this: HTMLElement) {
    const at = byTestId('board-column').findIndex((column) => column.contains(this));
    return new DOMRect(Math.max(at, 0) * 100, 0, 100, 400);
  };
  try {
    await pointer(card as HTMLElement, 'pointerdown', { clientX: 150, clientY: 50 });
    for (const clientX of [140, 60, 50])
      await pointer(document, 'pointermove', { clientX, clientY: 50 });
    await act(async () => {
      await new Promise((done) => setTimeout(done, 50));
    });
    await pointer(document, 'pointermove', { clientX: 52, clientY: 50 });
    await pointer(document, 'pointerup', { clientX: 52, clientY: 50 });
  } finally {
    HTMLElement.prototype.getBoundingClientRect = rect;
  }
  // The card is there at once; the move waits for its tracker's own name.
  expect(columns()).toEqual([['To Do', 2]]);
  expect(words().filter((line) => line.startsWith('tickets move'))).toEqual([]);
  await act(async () => answer());
  expect(words()).toContain('tickets move -- linear:FRN-27 Todo');
  expect(columns()).toEqual([['To Do', 2]]);
});
