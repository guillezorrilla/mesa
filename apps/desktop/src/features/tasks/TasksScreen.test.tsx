// @vitest-environment happy-dom
import type { ListedTicket, TicketScope, TrackerTickets } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import {
  button,
  click,
  envelope,
  failure,
  fakeBridge,
  fill,
  menuItems,
  pick,
  pointer,
  press,
  radio,
  renderWithMesa,
  toastTexts,
} from '@/lib/testing';
import { TasksScreen } from './TasksScreen';

const HARBOUR: TicketScope = { id: 'jira:s1/1', key: 'HBR', name: 'Harbour', site: 'Tide' };
const DOCS: TicketScope = { id: 'linear:t1', key: 'FRN', name: 'Docs' };
const GUEST: TicketScope = { id: 'jira:s1/board/12', name: 'Guest', kind: 'board' };
const API: TicketScope = { id: 'jira:s1/board/13', name: 'API', kind: 'board' };

const ticket = (
  provider: ListedTicket['provider'],
  key: string,
  summary: string,
  more: Partial<ListedTicket> = {},
): ListedTicket => ({
  id: `${provider}:${key}`,
  provider,
  key,
  summary,
  status: 'To Do',
  category: 'new',
  url: `https://tide.example.com/${key}`,
  mine: false,
  scope: provider === 'linear' ? DOCS : HARBOUR,
  sprint: null,
  epic: null,
  sessions: [],
  ...more,
});
const TICKETS = [
  ticket('jira', 'HBR-1', 'Tide chart shows UTC', {
    status: 'In Review',
    category: 'indeterminate',
    assignee: 'Mira Keel',
    sprint: { id: '7', name: 'Tide 7' },
    epic: { id: '9', name: 'Reliable tides' },
    sessions: [{ id: 'aaaaaaaa', project: 'lantern-cove', state: 'waiting-question' }],
  }),
  ticket('jira', 'HBR-2', 'Berth list drops the last row', {
    sprint: { id: '10', name: 'Tide 10' },
  }),
  ticket('linear', 'FRN-27', 'Changelog page', { assignee: 'mira keel' }),
];
const entry = (tracker: TrackerTickets['tracker'], more: Partial<TrackerTickets> = {}) => ({
  tracker,
  more: false,
  next: null,
  ...more,
});
const source = (id: string, connected: boolean) => ({
  id,
  label: id,
  connected,
  status: connected ? 'connected' : 'disconnected',
});
const PROJECTS = ['lantern-cove', 'basalt'].map((name) => ({
  name,
  label: name,
  path: `/src/${name}`,
  exists: true,
  hidden: false,
})) as unknown as Parameters<typeof TasksScreen>[0]['projects'];

/** Tasks over TICKETS in Jira and Linear, with GitHub failing and ClickUp never signed in to. */
async function tasks(answers: Record<string, (args: string[]) => unknown> = {}) {
  const went: string[] = [];
  const { bridge, calls } = fakeBridge({
    tickets: () =>
      envelope({
        trackers: [
          entry('jira', { more: true, next: '{"s1":"p2"}' }),
          entry('github', { error: 'GitHub answered 500' }),
          entry('clickup', { error: 'ClickUp is not connected', connect: 'clickup' }),
          entry('linear'),
        ],
        tickets: TICKETS,
      }),
    'tickets scopes': (args) => {
      const within = args.find((arg) => arg.startsWith('--in='))?.slice(5);
      const scopes = !within
        ? undefined
        : within === HARBOUR.id
          ? [GUEST, API]
          : [{ id: `jira:s1/sprint/${within.slice(-2)}`, name: 'Next up', kind: 'sprint' }];
      return envelope({
        trackers: scopes
          ? [{ tracker: 'jira', scopes, more: false }]
          : [
              { tracker: 'jira', scopes: [HARBOUR], more: false },
              { tracker: 'linear', scopes: [DOCS], more: false },
            ],
      });
    },
    'tickets views': () =>
      envelope([
        {
          name: 'Late tides',
          provider: 'jira',
          describe: 'Saved filter 4',
          following: ['basalt'],
        },
      ]),
    'tickets show': () =>
      envelope({
        labels: [],
        description: 'Show **local** time.',
        comments: [],
        mine: false,
        sessions: [{ id: 'aaaaaaaa', project: 'lantern-cove' }],
      }),
    'sources list': () =>
      envelope({
        sources: [
          source('atlassian', true),
          source('github', true),
          source('clickup', false),
          source('linear', true),
        ],
      }),
    prompts: () => envelope([]),
    ...answers,
  });
  const byTestId = await renderWithMesa(
    <TasksScreen projects={PROJECTS} sessions={[]} onSession={(id) => went.push(id)} />,
    bridge,
  );
  const words = () => calls.map((args) => args.slice(1).join(' '));
  const label = (name: string) =>
    document.querySelector<HTMLElement>(`[aria-label^="${name}"]`) ?? undefined;
  return {
    byTestId,
    went,
    words,
    label,
    groups: () =>
      [...document.querySelectorAll('[role="listbox"] [aria-expanded]')].map((g) => g.textContent),
    rows: () => byTestId('ticket-row').map((row) => row.dataset.ticket),
    listed: () =>
      words()
        .filter((line) => /^tickets( --|$)/.test(line))
        .at(-1),
  };
}

beforeEach(() => localStorage.clear());

test('the list groups by status, assignee, sprint or epic, and a row with a session has a chip with its project and state', async () => {
  const { byTestId, groups } = await tasks();
  expect(groups()).toEqual(['To Do2', 'In Review1']);
  expect(byTestId('session-chip').map((chip) => chip.textContent)).toEqual([
    'lantern-coveneeds you',
  ]);
  const by = async (name: string) => {
    await click(byTestId('group-by')[0]);
    const choices = [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')];
    expect(choices.map((each) => each.textContent)).toEqual([
      'Status',
      'Assignee',
      'Sprint',
      'Epic',
    ]);
    await click(choices.find((each) => each.textContent === name));
    return groups();
  };
  // One person in two trackers is one group.
  expect(await by('Assignee')).toEqual(['Mira Keel2', 'Unassigned1']);
  expect(await by('Sprint')).toEqual(['Tide 71', 'Tide 101', 'No sprint1']);
  expect(await by('Epic')).toEqual(['Reliable tides1', 'No epic2']);
});

test('a tracker that fails says so beside the others, one never signed in to asks only when it is picked, and Load more adds a page', async () => {
  let page = 0;
  const { byTestId, rows, words, listed } = await tasks({
    'tickets --tracker': (args) => {
      if (args.at(-1)?.startsWith('--after') === false)
        return envelope({
          trackers: [entry('clickup', { error: 'ClickUp is not connected', connect: 'clickup' })],
          tickets: [],
        });
      page++;
      return page === 1
        ? failure('the network is down', 'internal')
        : envelope({
            trackers: [entry('jira')],
            tickets: [ticket('jira', 'HBR-3', 'Buoy colors swap')],
          });
    },
  });
  const notices = () => byTestId('tracker-notice').map((notice) => notice.textContent);
  expect(notices()).toEqual(['GitHub answered 500Try again']);
  expect(rows()).toHaveLength(3);

  // A page that fails keeps the list and is asked for again only on Try again.
  await click(button('Load more Jira tickets'));
  expect(listed()).toBe('tickets --tracker jira --after={"s1":"p2"}');
  expect(notices()[0]).toBe('Jira the network is downTry again');
  expect(page).toBe(1);
  await click(button('Try again'));
  expect(rows()).toContain('jira:HBR-3');
  expect(button('Load more Jira tickets')).toBeUndefined();

  await click(radio('ClickUp'));
  expect(notices()).toEqual(['ClickUp Sign in with your ClickUp workspaceConnect']);
  expect(byTestId('tasks-screen')[0]?.textContent).toContain('Connect a tracker to see');
  expect(words()).toContain('tickets --tracker clickup');
});

test('the scope narrows to a project, then in one pick to a team board, and both are there on the next visit', async () => {
  const first = await tasks();
  expect(first.label('Board or sprint')).toBeUndefined();
  await pick(first.label('Scope'), 'Harbour');
  expect(first.listed()).toBe('tickets --tracker jira --scope=jira:s1/1');
  await pick(first.label('Board or sprint'), 'Guest');
  expect(first.listed()).toBe('tickets --tracker jira --scope=jira:s1/board/12');
  // Another team's board is one pick, and the picked board lists its own sprints.
  await pick(first.label('Board or sprint'), 'API');
  expect(first.listed()).toBe('tickets --tracker jira --scope=jira:s1/board/13');
  await pick(first.label('Board or sprint'), 'Next up');
  expect(first.listed()).toBe('tickets --tracker jira --scope=jira:s1/sprint/13');

  const again = await tasks();
  expect(again.words().filter((line) => /^tickets( --|$)/.test(line))).toEqual([
    'tickets --tracker jira --scope=jira:s1/sprint/13',
  ]);
  expect(again.label('Scope')?.textContent).toContain('Harbour');
  expect(again.label('Board or sprint')?.textContent).toContain('Next up');
  // All trackers lists everything; back in Jira it is the same team.
  await click(radio('All'));
  expect(again.listed()).toBe('tickets');
  await click(radio('Jira'));
  expect(again.listed()).toBe('tickets --tracker jira --scope=jira:s1/sprint/13');
});

test('search, Has a session and Assigned to me narrow the list, and a saved view stands in for the scope', async () => {
  const { byTestId, rows, listed } = await tasks();
  await fill('tasks-search', 'frn');
  expect(rows()).toEqual(['linear:FRN-27']);
  await fill('tasks-search', 'no such words');
  expect(byTestId('tasks-screen')[0]?.textContent).toContain(
    'No ticket matches among those read so far.',
  );
  await fill('tasks-search', '');
  await click(button('Has a session'));
  expect(listed()).toBe('tickets --with-session');
  await click(button('Assigned to me'));
  expect(listed()).toBe('tickets --with-session --mine');
  await click(byTestId('saved-views')[0]);
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')].find((each) =>
      each.textContent?.startsWith('Late tides'),
    ),
  );
  // The view says whose tickets it lists.
  expect(listed()).toBe('tickets --tracker jira --view=Late tides --with-session');
  expect(button('Assigned to me')?.disabled).toBe(true);
});

test('Manage views follows a saved view in a project, in its tracker when it had none, and removes it once sure', async () => {
  const { byTestId, words, label } = await tasks({
    'tickets tracker': (args) =>
      envelope({ project: 'lantern-cove', tracker: args.length > 5 ? 'jira' : null }),
    'tickets follow': () => envelope({ project: 'lantern-cove', following: ['Late tides'] }),
    'tickets views remove': () => envelope({ name: 'Late tides', provider: 'jira' }),
  });
  await click(byTestId('saved-views')[0]);
  await click(menuItems().find((item) => item.textContent === 'Manage views'));
  expect(byTestId('manage-views-dialog')[0]?.textContent).toContain('Followed by 1 project');
  await pick(button('Followed by 1 project'), 'lantern-cove');
  expect(words().filter((line) => /^tickets (tracker|follow)/.test(line))).toEqual([
    'tickets tracker -- lantern-cove',
    'tickets tracker -- lantern-cove jira',
    'tickets follow -- lantern-cove Late tides',
  ]);
  await press(document.activeElement, 'Escape');
  await click(label('Remove Late tides'));
  expect(words()).not.toContain('tickets views remove -- Late tides');
  await click(button('Remove, also from 1 project'));
  expect(words()).toContain('tickets views remove -- Late tides');
});

test("a view of another tracker than the project's says what to click, not a command", async () => {
  const { byTestId, words } = await tasks({
    'tickets tracker': () => envelope({ project: 'lantern-cove', tracker: 'linear' }),
  });
  await click(byTestId('saved-views')[0]);
  await click(menuItems().find((item) => item.textContent === 'Manage views'));
  await pick(button('Followed by 1 project'), 'lantern-cove');
  expect(toastTexts(byTestId)).toEqual([
    'lantern-cove tracks work in Linear, and Late tides is a Jira view. To follow it, open Ticket settings in Tasks, pick lantern-cove, click Change and choose Jira.',
  ]);
  expect(words().filter((line) => line.startsWith('tickets follow'))).toEqual([]);
});

test('a row opens its ticket over the list, a session starts from it in the project picked, and Escape closes it', async () => {
  const { byTestId, went, words } = await tasks({
    'tickets last-project': () => envelope({ scope: HARBOUR.id, project: null }),
    'tickets defaults': () =>
      envelope({
        notes: false,
        assign: false,
        progress: false,
        start: 'worktree',
        kind: 'session',
      }),
    import: () => envelope({ project: 'basalt', items: [], receipt: null }),
    'import goal': () => envelope({ source: 'jira', id: 'HBR-1', title: 'x', goal: 'Fix it' }),
    open: () => envelope({ id: 'bbbbbbbb', project: 'basalt', receipt: null }),
  });
  await click(byTestId('ticket-row')[2]);
  const panel = () => byTestId('task-panel')[0]?.textContent ?? '';
  expect(panel()).toContain('in Harbour, Tide 7, Reliable tides');
  expect(panel()).toContain('Show local time.');
  // The session on it, with the state the list gave, opens from here.
  expect(byTestId('ticket-session')[0]?.textContent).toBe('lantern-coveneeds youOpen session');
  await click(button('Open session'));
  expect(went).toEqual(['aaaaaaaa']);
  expect(byTestId('task-panel')).toHaveLength(0);

  await click(byTestId('ticket-row')[2]);
  await click(button('Start session'));
  // Escape is the dialog's first, then the panel's.
  await press(document.activeElement, 'Escape');
  expect(byTestId('start-chooser')).toHaveLength(0);
  expect(byTestId('task-panel')).toHaveLength(1);
  await click(button('Start session'));
  await pick(
    [...(byTestId('start-chooser')[0]?.querySelectorAll('button') ?? [])].find((row) =>
      row.textContent?.startsWith('Project'),
    ),
    'basalt',
  );
  await click(byTestId('start-chosen')[0]);
  expect(words()).toContain(
    'open --from=HBR-1 --exact-goal --no-parent --goal=Fix it --worktree -- basalt',
  );
  expect(words()).toContain(`tickets last-project -- ${HARBOUR.id} basalt`);
  expect(went).toEqual(['aaaaaaaa', 'bbbbbbbb']);

  await click(byTestId('ticket-row')[2]);
  await press(document.activeElement, 'Escape');
  expect(byTestId('task-panel')).toHaveLength(0);
});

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
  // Refused, it stays, and focus is back on the menu's button.
  expect(byTestId('ticket-status')[0]?.textContent).toBe('In Review');
  expect(document.activeElement).toBe(byTestId('ticket-status')[0]);
  expect(moved).toEqual(['Blocked', 'In Review', 'Blocked']);
  expect(label('Layout')?.textContent).toBe('ListBoard');
});

test('a comment written on the open ticket is added to it, and one its tracker refuses is still there after the panel closes', async () => {
  let refuse = true;
  const { byTestId, words } = await tasks({
    'tickets comment': () =>
      refuse ? failure('internal', 'Jira answered 500') : envelope({ key: 'HBR-1', receipt: null }),
  });
  await click(byTestId('ticket-row')[0]);
  const box = () => document.querySelector<HTMLTextAreaElement>('textarea[aria-label="Comment"]');
  expect(button('Comment')?.hasAttribute('disabled')).toBe(true);
  await fill(box(), 'Seen at the pier');
  await click(button('Comment'));
  await press(box(), 'Escape');
  expect(box()).toBeNull();
  await click(byTestId('ticket-row')[0]);
  expect(box()?.value).toBe('Seen at the pier');
  refuse = false;
  await click(button('Comment'));
  expect(words().filter((call) => call.startsWith('tickets comment'))).toHaveLength(2);
  expect(words().find((call) => call.startsWith('tickets comment'))).toMatch(
    / -- jira:HBR-\d Seen at the pier$/,
  );
  expect(box()?.value).toBe('');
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
