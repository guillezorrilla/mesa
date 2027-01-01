// @vitest-environment happy-dom
import { act } from 'react';
import { afterAll, beforeEach, expect, test } from 'vitest';
import { button, click, envelope, failure, fakeBridge, radio, renderWithMesa } from '@/lib/testing';
import { entry, tasks, ticket } from '../tasksFixture';
import { counts, drag } from './boardFixture';

beforeEach(() => localStorage.clear());
// The last board goes before its page does, and the timer of its search with it.
afterAll(async () => void (await renderWithMesa(null, fakeBridge().bridge)));

const COLUMNS = [
  { name: 'To Do', statuses: ['1'] },
  { name: 'Blocked', statuses: ['2'] },
  { name: 'Reviewing', statuses: ['3', '4'] },
  { name: 'Done', statuses: ['5'] },
];
const EPIC = { id: 'HBR-9', name: 'Reliable tides' };
const TICKETS = [
  ticket('jira', 'HBR-1', 'Tide chart shows UTC', { statusId: '1', epic: EPIC }),
  ticket('jira', 'HBR-2', 'Berth list drops a row', { statusId: '1' }),
  // Jira calls it Ready; its board shows it as Reviewing.
  ticket('jira', 'HBR-3', 'Gulls on the log', {
    status: 'Ready',
    category: 'indeterminate',
    statusId: '3',
    epic: EPIC,
  }),
];
const READY = { name: 'Ready', category: 'indeterminate', statusId: '3' };
const CHECKING = { name: 'Checking', category: 'indeterminate', statusId: '4' };

/** Tasks on a Jira board of COLUMNS, whose HBR-1 can move to `statuses`. */
async function board(
  statuses: unknown[] | Promise<unknown>,
  tickets = TICKETS,
  more: Parameters<typeof tasks>[0] = {},
) {
  localStorage.setItem('mesa.tasks.filter', JSON.stringify({ tracker: 'jira' }));
  const shown = await tasks({
    tickets: () => envelope({ trackers: [entry('jira', { columns: COLUMNS })], tickets }),
    'tickets statuses': async () =>
      envelope({ key: 'HBR-1', status: 'To Do', statuses: await statuses }),
    'tickets move': () => envelope({ key: 'HBR-1', moved: true, status: 'x', receipt: null }),
    ...more,
  });
  await click(radio('Board'));
  const moves = () => shown.words().filter((line) => line.startsWith('tickets move'));
  return { ...shown, moves };
}
const START = [
  ['To Do', 2],
  ['Blocked', 0],
  ['Reviewing', 1],
  ['Done', 0],
];
const REVIEWING = [
  ['To Do', 1],
  ['Blocked', 0],
  ['Reviewing', 2],
  ['Done', 0],
];

test("a view's own columns show in its order, empty ones too, and a status none of them holds gets one after them", async () => {
  const stray = ticket('jira', 'HBR-4', 'Lost buoy', { status: 'Parked', statusId: '8' });
  const { byTestId } = await board([], [...TICKETS, stray]);
  expect(counts(byTestId)).toEqual([...START, ['Parked', 1]]);
  expect(byTestId('board-head').at(-1)?.textContent).toBe('Parked1Not on the board');
});

test('the columns show with no ticket in them', async () => {
  const { byTestId } = await board([], []);
  expect(counts(byTestId).map(([name]) => name)).toEqual(['To Do', 'Blocked', 'Reviewing', 'Done']);
});

test('with only my tickets and none of them, it says so and offers the rest', async () => {
  const { byTestId } = await board([], []);
  await click(button('Assigned to me'));
  expect(byTestId('board-column')).toHaveLength(0);
  expect(button("Show everyone's")).toBeDefined();
});

test('a card dropped on a column it can have one status of moves there, and the columns it cannot go to dim', async () => {
  const { byTestId, moves } = await board([CHECKING]);
  await drag(byTestId, 'jira:HBR-1', 'Reviewing', () => {
    const dimmed = byTestId('board-column').filter((column) => column.dataset.dimmed);
    expect(dimmed.map((column) => column.getAttribute('aria-label'))).toEqual(['Blocked', 'Done']);
    expect(byTestId('status-zone')).toHaveLength(0);
  });
  expect(moves()).toEqual(['tickets move -- jira:HBR-1 Checking']);
  expect(counts(byTestId)).toEqual(REVIEWING);
});

test('a column it can have several statuses of shows each to drop it on', async () => {
  const { byTestId, moves } = await board([READY, CHECKING]);
  // The fixture lays a zone where its column is, so the first takes the drop.
  await drag(byTestId, 'jira:HBR-1', 'Reviewing', () =>
    expect(byTestId('status-zone').map((zone) => zone.textContent)).toEqual(['Ready', 'Checking']),
  );
  expect(moves()).toEqual(['tickets move -- jira:HBR-1 Ready']);
  expect(counts(byTestId)).toEqual(REVIEWING);
});

/** Statuses that are read once `answer` gives them. */
function late() {
  let answer = (_: unknown[]) => {};
  const read = new Promise((done) => {
    answer = done;
  });
  return { read, answer: (statuses: unknown[]) => act(async () => answer(statuses)) };
}
const choices = () => [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')];

test('dropped there before its statuses are read, it asks which', async () => {
  const { read, answer } = late();
  const { byTestId, moves } = await board(read);
  await drag(byTestId, 'jira:HBR-1', 'Reviewing');
  await answer([READY, CHECKING]);
  expect(moves()).toEqual([]);
  expect(choices().map((each) => each.textContent)).toEqual(['Ready', 'Checking']);
  await click(choices()[1]);
  expect(moves()).toEqual(['tickets move -- jira:HBR-1 Checking']);
  expect(counts(byTestId)).toEqual(REVIEWING);
});

test('a board left before it asks puts the card back, and it can move again', async () => {
  const { read, answer } = late();
  const { byTestId, moves } = await board(read);
  await drag(byTestId, 'jira:HBR-1', 'Reviewing');
  await click(radio('List'));
  await answer([READY, CHECKING]);
  await click(radio('Board'));
  expect(moves()).toEqual([]);
  expect(counts(byTestId)).toEqual(START);
  await drag(byTestId, 'jira:HBR-1', 'Reviewing');
  expect(moves()).toEqual(['tickets move -- jira:HBR-1 Ready']);
});

test('a status it can have that no column holds gets one while it is held', async () => {
  const qa = { name: 'QA', category: 'indeterminate', statusId: '9' };
  const { byTestId, moves } = await board([CHECKING, qa]);
  await drag(byTestId, 'jira:HBR-1', 'QA');
  expect(moves()).toEqual(['tickets move -- jira:HBR-1 QA']);
  expect(counts(byTestId).at(-1)).toEqual(['QA', 1]);
});

test('with none of them picked it goes back', async () => {
  const { read, answer } = late();
  const { byTestId, moves } = await board(read);
  await drag(byTestId, 'jira:HBR-1', 'Reviewing');
  await answer([READY, CHECKING]);
  await act(async () => {
    document.activeElement?.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }),
    );
  });
  expect(choices()).toEqual([]);
  expect(moves()).toEqual([]);
  expect(counts(byTestId)).toEqual(START);
});

test('a move that cannot be, or that Jira refuses, puts the card back and says why', async () => {
  const { read, answer } = late();
  const first = await board(read);
  await drag(first.byTestId, 'jira:HBR-1', 'Blocked');
  await answer([CHECKING]);
  expect(first.moves()).toEqual([]);
  expect(counts(first.byTestId)).toEqual(START);
  expect(document.body.textContent).toContain(
    'HBR-1 cannot move to Blocked now; it can move to Checking',
  );

  localStorage.clear();
  const { byTestId } = await board([CHECKING], TICKETS, {
    'tickets move': () => failure('Checking needs a reviewer', 'internal'),
  });
  await drag(byTestId, 'jira:HBR-1', 'Reviewing');
  expect(counts(byTestId)).toEqual(START);
  expect(document.body.textContent).toContain('Checking needs a reviewer');
});

test('grouped by epic, the board keeps its columns in a row per epic that folds, and a card moves within its row', async () => {
  const { byTestId, moves } = await board([CHECKING]);
  const badges = () => byTestId('part-badge').map((badge) => badge.title);
  expect(badges()).toEqual(['Epic: Reliable tides', 'Epic: Reliable tides']);
  await click(byTestId('group-by')[0]);
  const choice = [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')];
  expect(choice.map((each) => each.textContent)).toEqual(['Status', 'Assignee', 'Sprint', 'Epic']);
  await click(choice[3]);
  // The row says it.
  expect(badges()).toEqual([]);
  expect(byTestId('board-head').map((head) => head.textContent)).toEqual([
    'To Do2',
    'Blocked0',
    'Reviewing1',
    'Done0',
  ]);
  const filled = () => counts(byTestId).filter(([, cards]) => cards);
  expect(filled()).toEqual([
    ['Reliable tides, To Do', 1],
    ['Reliable tides, Reviewing', 1],
    ['No epic, To Do', 1],
  ]);
  await drag(byTestId, 'jira:HBR-1', 'No epic, Reviewing');
  expect(moves()).toEqual([]);
  await drag(byTestId, 'jira:HBR-1', 'Reliable tides, Reviewing');
  expect(moves()).toEqual(['tickets move -- jira:HBR-1 Checking']);
  expect(filled()).toEqual([
    ['Reliable tides, Reviewing', 2],
    ['No epic, To Do', 1],
  ]);
  const [epic] = byTestId('board-lane');
  await click(epic);
  expect(epic?.getAttribute('aria-expanded')).toBe('false');
  expect(filled()).toEqual([['No epic, To Do', 1]]);
});

test("with every tracker on one board, a GitHub milestone is a row beside the others' epics and projects, each with its tracker", async () => {
  const milestone = { id: '1', name: 'v2' };
  const { byTestId } = await tasks({
    tickets: () =>
      envelope({
        trackers: [entry('jira'), entry('github')],
        tickets: [
          ticket('jira', 'HBR-1', 'Tide chart shows UTC', { epic: EPIC }),
          ticket('github', 'tide-co/quay#7', 'Fix the chart', { status: 'Open', milestone }),
          ticket('github', 'tide-co/quay#8', 'Gulls on the log', { status: 'Open' }),
        ],
      }),
  });
  await click(radio('Board'));
  expect(byTestId('part-badge').map((badge) => badge.title)).toEqual([
    'Milestone: v2',
    'Epic: Reliable tides',
  ]);
  await click(byTestId('group-by')[0]);
  await click([...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')][3]);
  const lanes = byTestId('board-lane');
  expect(lanes.map((lane) => lane.textContent)).toEqual([
    'Reliable tides1',
    'v21',
    'No epic or project1',
  ]);
  // The fold arrow, and the tracker of all but the last.
  expect(lanes.map((lane) => lane.querySelectorAll('svg').length)).toEqual([2, 2, 1]);
  expect(byTestId('board-head').map((head) => head.textContent)).toEqual([
    'Open2',
    'To Do1',
    'In Progress0',
    'Done0',
  ]);
});

test("GitHub's issues group by milestone, and Linear's by what it calls a cycle and a project", async () => {
  const keep = (tracker: string) =>
    localStorage.setItem('mesa.tasks.filter', JSON.stringify({ tracker, grouping: 'epic' }));
  const offered = async () => {
    const button = document.querySelector<HTMLElement>('[data-testid="group-by"]');
    await click(button ?? undefined);
    return [...document.querySelectorAll('[role="menuitemradio"]')].map((each) => each.textContent);
  };
  keep('github');
  const github = await tasks();
  // It has no epic to go on grouping by.
  expect(github.byTestId('group-by')[0]?.textContent).toContain('Status');
  expect(await offered()).toEqual(['Status', 'Assignee', 'Milestone']);
  keep('linear');
  const linear = await tasks();
  expect(linear.byTestId('group-by')[0]?.textContent).toContain('Project');
  expect(await offered()).toEqual(['Status', 'Assignee', 'Cycle', 'Project']);
});
