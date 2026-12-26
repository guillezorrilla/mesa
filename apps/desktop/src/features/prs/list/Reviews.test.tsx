// @vitest-environment happy-dom
import type { PrDetail, PrList, PrRow, PrSession, PrSetupRow, TreeRow } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test, vi } from 'vitest';
import {
  button,
  choose,
  click,
  deferred,
  envelope,
  failure,
  fakeBridge,
  fill,
  managedRow,
  prDetail,
  press,
  prRow,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { inside } from '@/lib/testing/showPr';
import { NavigateContext } from '@/lib/window/useNavigate';
import type { ReviewsView, WorkspaceView } from '@/lib/window/workspaceView';
import { ReviewsScreen } from '../ReviewsScreen';
import { PRS_EVERY_MS, PRS_LANDING_MS, PRS_STALE_MS, PrsContext, usePrs } from '../usePrs';

// Invented projects and people: storefront on GitHub, atlas-api on Bitbucket, pos-bridge without twg.

const NOW = Date.now();
const ago = (minutes: number) => new Date(NOW - minutes * 60_000).toISOString();
const since = { lastWord: ago(600), commits: 0, replies: 0, resolved: 0, threads: 0 };
const pr = (number: number, title: string, over: Partial<PrRow> = {}): PrRow =>
  prRow({ number, title, branch: `feat/${number}`, updatedAt: ago(30), ...over });
const bitbucket = { project: 'atlas-api', provider: 'bitbucket' } as const;
const blocked: PrSetupRow = {
  project: 'pos-bridge',
  provider: 'bitbucket',
  cli: 'twg',
  state: 'unauthenticated',
  next: 'twg login',
};
/** A pull request of every reason `mesa prs` gives, as core orders them. */
const ROWS: PrRow[] = [
  pr(47, 'Show tide times', { author: 'Ann Moor' }),
  pr(31, 'Try a gauge three times', { ...bitbucket, author: 'Kit Vale' }),
  pr(39, 'Keep the night watch log', {
    author: 'Kit Vale',
    reason: 'replies',
    since: { ...since, replies: 2 },
    threads: { open: 2, total: 3, replied: 2 },
    reviewers: [
      { name: 'Sam Reyes', verdict: 'approved' },
      { name: 'Ann Moor', verdict: 'changes' },
      { name: 'Rui Tan', verdict: 'unanswered' },
    ],
  }),
  pr(52, 'Refuse a long boat', {
    author: 'Sam Reyes',
    reason: 'updated',
    since: { ...since, commits: 2, resolved: 2, threads: 3 },
    checks: { state: 'failing', failing: 1 },
    additions: 18,
    deletions: 3,
    files: 3,
  }),
  pr(49, 'Show the depth in feet', { reason: 'unsent', unsent: 2 }),
  pr(36, 'Move the timetable', {
    turn: 'waiting',
    reason: 'conflict',
    verdict: 'changes',
    conflict: true,
  }),
  pr(35, 'Paint the jetty', { turn: 'waiting', reason: 'draft', draft: true, author: 'Rui Tan' }),
  pr(34, 'Count the ropes', {
    turn: 'waiting',
    reason: 'approved',
    verdict: 'approved',
    checks: { state: 'pending', failing: 0 },
  }),
  pr(33, 'Oil the winch', { turn: 'waiting', reason: 'changes', verdict: 'changes' }),
  pr(32, 'Log the fog', { turn: 'waiting', reason: 'commented', verdict: 'commented' }),
  pr(30, 'Rename a buoy', {
    turn: 'waiting',
    reason: 'other',
    threads: null,
    checks: null,
    additions: null,
    deletions: null,
    files: null,
  }),
  pr(55, 'Cache the berth map', {
    turn: 'ready',
    reason: 'approved',
    verdict: 'approved',
    bucket: 'done',
    threads: { open: 0, total: 2, replied: 0 },
  }),
  pr(56, 'Sort the berths', {
    ...bitbucket,
    turn: 'ready',
    reason: 'approved',
    verdict: 'approved',
    bucket: 'done',
    checks: { state: 'none', failing: 0 },
  }),
  pr(20, 'Ring the bell', {
    turn: 'done',
    reason: 'merged',
    verdict: 'approved',
    bucket: 'done',
  }),
  pr(21, 'Fly a flag', { turn: 'done', reason: 'closed', bucket: 'done' }),
];
const LIST: PrList = { prs: ROWS, blocked: [blocked], problems: [], quiet: ['kiosk'] };

beforeEach(() => localStorage.clear());

const review = (id: string, number: number, state: 'working' | 'idle') =>
  managedRow(id, {
    project: 'storefront',
    review: { pr: number, round: 1, mode: 'drafts', head: 'abc' },
    lastState: { state, confidence: 0.95, at: ago(5), source: 'hook' },
  } as Partial<ReturnType<typeof managedRow>>);

/** The Reviews screen on `answers`, and the views it opened. */
async function reviews(
  answers: Parameters<typeof fakeBridge>[0] = {},
  opts: { sessions?: TreeRow[]; project?: string; view?: ReviewsView } = {},
) {
  const views: WorkspaceView[] = [];
  const { bridge, calls } = fakeBridge({
    prs: () => envelope(LIST),
    'prs setup': () => envelope([]),
    'prs defaults': () => envelope({ review: 'drafts' }),
    ...answers,
  });
  function Screen() {
    const prs = usePrs();
    return (
      <NavigateContext value={(view) => views.push(view)}>
        <PrsContext value={prs}>
          <ReviewsScreen
            view={opts.view ?? { kind: 'reviews' }}
            onView={(view) => views.push(view)}
            project={opts.project ?? ''}
            onProject={(project) => views.push({ kind: 'reviews', project })}
            sessions={opts.sessions ?? []}
          >
            The pull request
          </ReviewsScreen>
        </PrsContext>
      </NavigateContext>
    );
  }
  const byTestId = await renderWithMesa(<Screen />, bridge);
  const row = (number: number) =>
    byTestId('queue-row').find((el) => el.textContent?.includes(` #${number}`));
  return {
    byTestId,
    views,
    row,
    reason: (number: number) =>
      row(number)?.querySelector('[data-testid="pr-reason"]')?.textContent,
    step: (number: number) => row(number)?.querySelector('td:last-child button')?.textContent,
    titles: () => byTestId('queue-group').map((el) => el.querySelector('th')?.textContent),
    tabs: () => [...document.querySelectorAll('[role="tab"]')].map((el) => el.textContent),
    lists: () =>
      calls.filter((c) => c[1] === 'prs' && c[2] !== '--kept' && /^(--|$)/.test(c[2] ?? '')),
    asked: (command: string) =>
      calls.filter((c) => c[1] === 'prs' && c[2] === command).map((c) => c.slice(1).join(' ')),
  };
}
const filter = () =>
  document.querySelector<HTMLInputElement>('[aria-label="Filter pull requests"]') ?? undefined;

test('each row says whose turn it is, why, and its one next step', async () => {
  const { titles, tabs, reason, step, row, lists } = await reviews();
  expect(lists()).toEqual([['--json', 'prs', '--done']]);
  expect(titles()).toEqual([
    'Your turn5',
    'Ready to merge2',
    'Waiting on others6',
    'Done this week2',
  ]);
  expect(tabs()).toEqual(['All15', 'Your turn5', 'Waiting8', 'Done2', 'Yours0']);
  const said = (number: number) => [reason(number), step(number)];
  expect(said(47)).toEqual(['Ann Moor asked for your review', 'Start review']);
  expect(said(39)).toEqual(['Kit Vale replied, 2 of your comments answered', 'Read the answers']);
  expect(said(52)).toEqual([
    'Sam Reyes pushed 2 commits, 2 of your 3 comments resolved',
    'See what changed',
  ]);
  expect(said(49)).toEqual(['2 drafts you have not sent', 'Finish review']);
  expect(said(55)).toEqual(['You approved it and every check passes', 'Merge']);
  expect(said(56)).toEqual(['You approved it and it has no checks', 'Merge']);
  expect(said(36)).toEqual(['You asked for changes, and it conflicts with its base', 'Open']);
  expect(said(35)).toEqual(['Rui Tan still has it as a draft', 'Open']);
  expect(said(34)).toEqual(['You approved it, and its checks are running', 'Open']);
  expect(said(33)).toEqual(['You asked for changes, nothing new since', 'Open']);
  expect(said(32)).toEqual(['You commented, nothing new since', 'Open']);
  expect(said(30)).toEqual(['Your review is not asked for', 'Open']);
  expect(said(20)).toEqual(['You approved it', 'Open']);
  expect(said(21)).toEqual(['Closed without a merge', 'Open']);
  // Only the first of Your turn has the filled button.
  expect(
    [...document.querySelectorAll('td:last-child button[data-variant="default"]')].map(
      (el) => el.closest('tr') === row(47),
    ),
  ).toEqual([true, true]);
});

test('a row has its comments, checks, other reviewers, size and badges, and Unknown for one not given', async () => {
  const { row } = await reviews();
  const cells = (number: number) =>
    [...(row(number)?.querySelectorAll('td') ?? [])].slice(2, 6).map((el) => el.textContent);
  expect(cells(39).slice(0, 2)).toEqual(['2 open2 new', 'Pass']);
  expect(cells(39)[2]).toContain('Sam Reyes approved');
  expect(cells(39)[2]).toContain('Ann Moor asked for changes');
  expect(cells(39)[2]).toContain('+1Rui Tan has not answered');
  expect(cells(52)).toEqual(['None', '1 failing', 'Only you', '+18 -33 files']);
  expect(cells(55)[0]).toBe('All resolved');
  expect(cells(30)).toEqual(['Unknown', 'Unknown', 'None', 'Unknown']);
  const badge = (number: number) => row(number)?.querySelector('[data-slot="badge"]')?.textContent;
  expect([36, 35, 20, 21, 47].map(badge)).toEqual([
    'Conflicts',
    'Draft',
    'Merged',
    'Closed',
    undefined,
  ]);
});

test('a review session says what it does, then leaves its findings to decide on', async () => {
  const found = ROWS.map((row) => (row.number === 49 ? { ...row, unsent: 3, undecided: 2 } : row));
  const { reason, step } = await reviews(
    { prs: () => envelope({ ...LIST, prs: found }) },
    { sessions: [review('aaaaaaaa', 47, 'working'), review('bbbbbbbb', 49, 'idle')] },
  );
  expect([reason(47), step(47)]).toEqual(['Claude Code is reading the changes', 'Open']);
  expect([reason(49), step(49)]).toEqual([
    'Claude Code reviewed it, 2 findings to decide on',
    'Decide',
  ]);
});

const session = (over: Partial<PrSession> = {}): PrSession => ({
  id: 'ho000001',
  name: 'Tide watch',
  agent: 'claude',
  bot: 'tide-scout',
  as: 'findings',
  ...over,
});
/** The list with `over` on some rows, by number. */
const listWith = (over: Record<number, Partial<PrRow>>) => () =>
  envelope({ ...LIST, prs: ROWS.map((row) => ({ ...row, ...over[row.number] })) });

test('the Session column names who is behind a pull request with its state now, and opens it', async () => {
  const home = managedRow('ho000001', {
    project: 'storefront',
    bot: 'tide-scout',
    home: true,
    lastState: { state: 'working', confidence: 0.95, at: ago(1), source: 'hook' },
  } as Partial<ReturnType<typeof managedRow>>);
  const gone = session({ id: 'gone0001', gone: true });
  const old = session({ id: 'aaaa0001', name: 'Tide alarms', as: 'branch', ended: 'stopped' });
  const { bot: _, ...mine } = old;
  const { row, reason, step, views } = await reviews(
    {
      prs: listWith({
        49: { unsent: 3, undecided: 3, sessions: [session(), { ...mine, as: 'review' }] },
        39: { sessions: [gone] },
        36: { turn: 'mine', reason: 'changes', sessions: [mine] },
      }),
    },
    { sessions: [home] },
  );
  const cell = (number: number) => row(number)?.querySelectorAll('td')[1];
  expect(document.querySelectorAll('thead th')[1]?.textContent).toBe('Session');
  expect(cell(49)?.textContent).toBe('Tide scoutWorking+1Tide alarms');
  // It works on something: that is no word of this pull request being read.
  expect([reason(49), step(49)]).toEqual([
    'Tide scout reviewed it, 3 findings to decide on',
    'Decide',
  ]);
  expect(cell(39)?.textContent).toBe('Tide scout');
  expect(cell(39)?.querySelector('button')).toBeNull();
  expect(cell(47)?.textContent).toBe('');
  await click(cell(49)?.querySelector('button') ?? undefined);
  expect(views).toEqual([{ kind: 'session', id: 'ho000001' }]);
  await click(tab('Yours'));
  expect(cell(36)?.textContent).toBe('Tide alarmsStopped');
});

// The width is the browser's to apply: here, that the head and each row fold as one, no cell left out.
test('in a narrow window the Session column folds with the others, under the title', async () => {
  const { row } = await reviews();
  const folds = (el: Element | null | undefined) =>
    [...(el?.classList ?? [])].filter((name) => name.startsWith('@max-['));
  const head = document.querySelector('thead tr');
  expect(folds(head).length).toBeGreaterThan(0);
  expect(folds(row(47))).toEqual(folds(head));
  const cells = [...(row(47)?.querySelectorAll('td') ?? [])];
  expect(cells).toHaveLength(head?.children.length ?? 0);
  expect(cells.map((cell) => folds(cell).length > 0)).toEqual(cells.map(() => true));
  // Session starts the second line, below the title.
  expect(folds(cells[1])).toEqual(expect.arrayContaining(folds(cells[2])));
});

test('a review a bot started since the list was read shows at once, by the name of the bot', async () => {
  const started = { ...review('cccccccc', 47, 'working'), bot: 'tide-scout' };
  const { row, reason } = await reviews({}, { sessions: [started] });
  expect(reason(47)).toBe('Tide scout is reading the changes');
  expect(row(47)?.querySelectorAll('td')[1]?.textContent).toBe('Tide scoutWorking');
});

test('the tabs and the filter narrow the rows, and no match says so with a way back', async () => {
  const { byTestId, titles, tabs, row } = await reviews();
  await click(tab('Waiting'));
  expect(titles()).toEqual(['Ready to merge2', 'Waiting on others6']);
  await click(tab('All'));
  for (const [query, number] of [
    ['night WATCH', 39],
    ['sam reyes', 52],
    ['feat/49', 49],
    ['#55', 55],
  ] as const) {
    await fill(filter(), query);
    expect(byTestId('queue-row')).toHaveLength(1);
    expect(row(number)).toBeDefined();
  }
  await fill(filter(), 'lighthouse');
  expect(byTestId('queue-empty')[0]?.textContent).toContain('matches "lighthouse"');
  expect(tabs()).toEqual(['All0', 'Your turn0', 'Waiting0', 'Done0', 'Yours0']);
  await click(button('Clear the filter'));
  expect(byTestId('queue-row')).toHaveLength(ROWS.length);
});

const refresh = () =>
  click(document.querySelector<HTMLElement>('[aria-label="Refresh"]') ?? undefined);

test('an empty list says so once, and still names a project that could not be read', async () => {
  const reason = 'Bitbucket asks Mesa to wait. Try again in a minute.';
  let problems: PrList['problems'] = [];
  const { byTestId } = await reviews({
    prs: () => envelope({ ...LIST, prs: [], blocked: [], problems } satisfies PrList),
  });
  const said = () => byTestId('queue-empty')[0]?.textContent;
  expect(said()).toBe('Nothing to reviewNew review requests show up here.');
  expect(document.body.textContent).not.toContain('No open pull requests');
  await click(tab('Waiting'));
  expect(said()).toBe('You are not waiting on anyonePull requests you answered show up here.');
  await click(tab('All'));

  // Bitbucket's limit is the account's: one line, whatever the number of projects.
  problems = ['atlas-api', 'pos-bridge'].map((project) => ({ project, reason }));
  await refresh();
  expect(said()).toContain('Nothing to review in what could be read');
  expect(byTestId('pr-problem').map((el) => el.textContent)).toEqual([
    `atlas-api, pos-bridge ${reason}`,
  ]);
});

test('Refresh reads the rows that show again, and the list shows what it says', async () => {
  let prs = ROWS;
  const { byTestId, lists } = await reviews({ prs: () => envelope({ ...LIST, prs }) });
  prs = ROWS.slice(0, 1);
  await refresh();
  expect(lists().slice(1)).toEqual([['--json', 'prs', '--done', '--fresh']]);
  expect(byTestId('queue-row')).toHaveLength(1);
});

const status = () =>
  [...document.querySelectorAll('[role="status"]')].map((el) => el.textContent).join(' ');

test('the last list shows at once and says it is refreshing, then the new one takes its place', async () => {
  const fresh = deferred();
  const readAt = ago(90);
  const { byTestId, titles } = await reviews({
    prs: () => fresh.promise,
    'prs --kept': () => envelope({ ...LIST, prs: ROWS.slice(0, 2), readAt }),
  });
  expect(byTestId('queue-row')).toHaveLength(2);
  expect(byTestId('queue-loading')).toHaveLength(0);
  expect(status()).toContain('Refreshing...');
  await act(async () => fresh.resolve(envelope(LIST)));
  expect(byTestId('queue-row')).toHaveLength(ROWS.length);
  expect(titles()[0]).toBe('Your turn5');
  expect(status()).not.toContain('Refreshing...');
});

test('the first time, the pull requests of a project show as soon as it is read', async () => {
  vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
  try {
    let prs: PrRow[] = [];
    const { byTestId } = await reviews({
      prs: () => new Promise(() => undefined),
      'prs --kept': () => envelope({ prs, blocked: [], problems: [], quiet: [], readAt: null }),
    });
    expect(byTestId('queue-loading')).toHaveLength(1);
    prs = ROWS.slice(0, 1);
    await act(async () => void (await vi.advanceTimersByTimeAsync(PRS_LANDING_MS)));
    expect(byTestId('queue-row')).toHaveLength(1);
  } finally {
    vi.useRealTimers();
  }
});

test('no row moves under the pointer: a newer list waits until it is off the rows', async () => {
  const [fresh, last] = [deferred(), deferred()];
  const { byTestId } = await reviews({
    prs: () => fresh.promise,
    'prs --kept': () => last.promise,
  });
  const [box] = byTestId('reviews-list');
  const point = (type: string) =>
    act(async () => void box?.dispatchEvent(new MouseEvent(type, { bubbles: true })));
  // There before the first rows are.
  await point('pointerover');
  await act(async () =>
    last.resolve(envelope({ ...LIST, prs: ROWS.slice(0, 2), readAt: ago(90) })),
  );
  await act(async () => fresh.resolve(envelope(LIST)));
  expect(byTestId('queue-row')).toHaveLength(2);
  expect(status()).toContain('Updates when the pointer is off the list');
  await point('pointerout');
  expect(byTestId('queue-row')).toHaveLength(ROWS.length);
});

test('J and K move between rows, slash goes to the filter, and typing there moves nothing', async () => {
  const { byTestId, views } = await reviews();
  const rows = byTestId('pr-row');
  await press(document.body, 'j');
  expect(document.activeElement).toBe(rows[0]);
  await press(document.activeElement, 'j');
  await press(document.activeElement, 'j');
  await press(document.activeElement, 'k');
  expect(document.activeElement).toBe(rows[1]);
  // Enter is the button's own click.
  await click(document.activeElement as HTMLElement);
  expect(views).toEqual([{ kind: 'pr', project: 'atlas-api', number: 31 }]);
  await press(document.activeElement, '/');
  expect(document.activeElement).toBe(filter());
  await press(document.activeElement, 'j');
  expect(document.activeElement).toBe(filter());
});

test('Start review starts it the way the project does and opens its session', async () => {
  const { row, views, asked } = await reviews({
    'prs defaults': () => envelope({ review: 'post' }),
    'prs start': () =>
      envelope({
        session: 'rev00001',
        round: 1,
        mode: 'post',
        worktree: '/wt/review/47',
        head: 'abc1234',
        existing: false,
      }),
  });
  const start = row(47)?.querySelector<HTMLElement>('[data-testid="start-review"]');
  expect(start?.textContent).toBe('Review and post');
  await click(start ?? undefined);
  expect(asked('start')).toEqual(['prs start --post -- storefront 47']);
  expect(views).toEqual([{ kind: 'session', id: 'rev00001' }]);
});

const ready = (over: Partial<PrDetail> = {}) => ({
  'prs show': () => envelope(prDetail({ number: 55, ...over })),
  'prs merge': () => envelope({ number: 55, receipt: null }),
});

test("Merge asks first, goes in the repository's way, and reads the list again", async () => {
  const { byTestId, asked, lists } = await reviews(ready());
  await click(byTestId('step-merge')[0]);
  expect(asked('merge')).toEqual([]);
  expect(byTestId('merge-pr-dialog')[0]?.textContent).toContain('Merge #55 into main?');
  await click(byTestId('confirm-merge-pr')[0]);
  expect(asked('merge')).toEqual([
    `prs merge --caller app --squash --head=${prDetail().headSha} -- storefront 55`,
  ]);
  expect(lists()).toHaveLength(2);
  expect(byTestId('merge-pr-dialog')).toHaveLength(0);
});

test('Merge is not offered once it turns out I may not', async () => {
  const { byTestId, asked } = await reviews(ready({ mayMerge: false }));
  await click(byTestId('step-merge')[0]);
  expect(byTestId('merge-pr-dialog')[0]?.textContent).toContain('You may not merge in storefront');
  expect((byTestId('confirm-merge-pr')[0] as HTMLButtonElement).disabled).toBe(true);
  expect(asked('merge')).toEqual([]);
});

test('Merge waits when the branch moved after the list was read, and the list is read again', async () => {
  const approved = { reason: 'approved', headSha: 'aaaaaaaaaaaa' } as const;
  const prs = [
    pr(55, 'Ring the bell', { ...approved, turn: 'ready' }),
    pr(57, 'Oil the lamp', { ...approved, turn: 'waiting', mayMerge: false }),
  ];
  const { byTestId, asked, lists, reason, step } = await reviews({
    ...ready(),
    prs: () => envelope({ prs, blocked: [], problems: [], quiet: [] } satisfies PrList),
  });
  expect(reason(57)).toBe('You approved it, and you may not merge it');
  expect(step(57)).toBe('Open');
  await click(byTestId('step-merge')[0]);
  expect(byTestId('merge-pr-dialog')[0]?.textContent).toContain('new commits since this list');
  expect((byTestId('confirm-merge-pr')[0] as HTMLButtonElement).disabled).toBe(true);
  const before = lists().length;
  await click(button('Cancel'));
  expect(asked('merge')).toEqual([]);
  expect(lists()).toHaveLength(before + 1);
});

test('a merge that is refused reads the list again too', async () => {
  const { byTestId, lists } = await reviews({
    ...ready(),
    'prs merge': () => failure('it has new commits, so it was not merged', 'usage'),
  });
  await click(byTestId('step-merge')[0]);
  await click(byTestId('confirm-merge-pr')[0]);
  expect(lists()).toHaveLength(2);
});

test('a merge in one project reads the list of every project again too', async () => {
  const { byTestId, lists } = await reviews(ready(), { project: 'storefront' });
  const every = () => lists().filter((c) => !c.includes('--project')).length;
  const before = every();
  await click(byTestId('step-merge')[0]);
  await click(byTestId('confirm-merge-pr')[0]);
  expect(every()).toBe(before + 1);
});

test('a signed out CLI keeps its set up line, also with nothing else to show', async () => {
  const { byTestId, views } = await reviews({
    prs: () =>
      envelope({
        prs: [],
        blocked: [blocked],
        problems: [{ project: 'atlas-api', reason: 'twg timeout' }],
        quiet: [],
      } satisfies PrList),
  });
  expect(byTestId('queue-empty')[0]?.textContent).toContain('could be read');
  expect(byTestId('pr-setup-row')[0]?.textContent).toContain('pos-bridge Connect Bitbucket');
  expect(byTestId('pr-problem')[0]?.textContent).toBe('atlas-api twg timeout');
  await click(button('Set up'));
  expect(views).toEqual([{ kind: 'prs-setup', project: 'pos-bridge' }]);
});

test('pull requests that did not read are named under those that did', async () => {
  const reason = 'Could not read #31, #33. Mesa tries again at the next read.';
  const lock = pr(40, 'Bump the lock file', {
    ...bitbucket,
    additions: null,
    deletions: null,
    files: 1,
  });
  const { byTestId, row } = await reviews({
    prs: () =>
      envelope({
        ...LIST,
        prs: [lock],
        blocked: [],
        missing: [{ project: 'atlas-api', reason }],
      } satisfies PrList),
  });
  expect(byTestId('pr-missing')[0]?.textContent).toBe(`atlas-api ${reason}`);
  expect(byTestId('pr-problem')).toHaveLength(0);
  // The size is of the lines that are counted, and here none are.
  expect(row(40)?.textContent).toContain('1 file');
  expect(row(40)?.textContent).not.toContain('+0');
});

test('with none to show, the ones that did not read are not said to need nothing', async () => {
  const missing = [{ project: 'atlas-api', reason: 'Could not read #31.' }];
  const { byTestId } = await reviews({
    prs: () =>
      envelope({ prs: [], blocked: [], problems: [], quiet: [], missing } satisfies PrList),
  });
  expect(byTestId('queue-empty')[0]?.textContent).toBe(
    'Nothing to review in what could be readBelow is what could not.',
  );
});

test('a list still being read and one that failed each say so, and Try again reads it again', async () => {
  const waiting = await reviews({ prs: () => new Promise(() => undefined) });
  expect(waiting.byTestId('queue-loading')).toHaveLength(1);

  let fails = true;
  const { byTestId } = await reviews({
    prs: () => (fails ? failure('the vault is locked', 'locked') : envelope(LIST)),
  });
  expect(byTestId('reviews-list')[0]?.textContent).toContain('the vault is locked');
  fails = false;
  await click(button('Try again'));
  expect(byTestId('queue-row')).toHaveLength(ROWS.length);
});

test('a next step and the words about checks open on what they say', async () => {
  const { row, views } = await reviews();
  const press = (number: number) =>
    click(row(number)?.querySelector<HTMLElement>('td:last-child button') ?? undefined);
  await press(39);
  await press(52);
  await press(49);
  await click(inside(row(52), '1 failing'));
  expect(views).toEqual([
    { kind: 'pr', project: 'storefront', number: 39, at: 'answers' },
    { kind: 'pr', project: 'storefront', number: 52, at: 'changed' },
    { kind: 'pr', project: 'storefront', number: 49, at: 'finish' },
    { kind: 'pr', project: 'storefront', number: 52, at: 'checks' },
  ]);
});

test('a setup shows in place of the list, with the way back to its project', async () => {
  const { byTestId, views } = await reviews(
    {},
    { view: { kind: 'prs-setup', project: 'storefront' }, project: 'storefront' },
  );
  expect(byTestId('reviews-screen')[0]?.textContent).toContain('The pull request');
  expect(byTestId('queue-row')).toHaveLength(0);
  await click(byTestId('back-to-reviews')[0]);
  expect(views).toEqual([{ kind: 'reviews', project: 'storefront' }]);
});

/** My own pull requests, one of each place it can stand in. */
const MINE: PrRow[] = [
  pr(61, 'Dredge the slip', { reason: 'changes', checks: { state: 'failing', failing: 1 } }),
  pr(62, 'Light the pier', { reason: 'comments', threads: { open: 2, total: 3, replied: 0 } }),
  pr(63, 'Tar the hull', { ...bitbucket, reason: 'approved', conflict: true }),
  pr(64, 'Splice a line', { reason: 'unreviewed' }),
].map((row) => ({ ...row, turn: 'mine', bucket: 'other' }));

test('Yours has my own, each with where it stands and Open, and no other tab counts them', async () => {
  const { byTestId, tabs, titles, reason, step, row, views } = await reviews({
    prs: () => envelope({ ...LIST, prs: [...ROWS, ...MINE] }),
  });
  expect(tabs()).toEqual(['All15', 'Your turn5', 'Waiting8', 'Done2', 'Yours4']);
  expect(byTestId('queue-row')).toHaveLength(ROWS.length);
  await click(tab('Yours'));
  expect(titles()).toEqual(['Yours4']);
  expect(MINE.map(({ number }) => [reason(number), step(number)])).toEqual([
    ['Changes asked for', 'Open'],
    ['2 open comments', 'Open'],
    ['Approved', 'Open'],
    ['Waiting for a review', 'Open'],
  ]);
  expect(row(61)?.textContent).toContain('1 failing');
  expect(row(63)?.textContent).toContain('Conflicts');
  await click(row(64)?.querySelector<HTMLElement>('td:last-child button') ?? undefined);
  expect(views).toEqual([{ kind: 'pr', project: 'storefront', number: 64 }]);
});

test('Yours with nothing in it says so in its own words', async () => {
  const { byTestId } = await reviews();
  await click(tab('Yours'));
  expect(byTestId('queue-empty')[0]?.textContent).toContain('You have no open pull requests');
});

test('Everyone is of one project, reads when it is opened, and changes no other count', async () => {
  const notForMe = pr(70, 'Name the gulls', { bucket: 'other', turn: 'waiting', reason: 'other' });
  const { byTestId, lists, tabs, row, views } = await reviews(
    {
      prs: (args) =>
        envelope({
          ...LIST,
          prs: [...ROWS, ...MINE, ...(args.includes('--all') ? [notForMe] : [])],
        }),
    },
    { project: 'storefront' },
  );
  const rest = ['All15', 'Your turn5', 'Waiting8', 'Done2', 'Yours4'];
  expect(tabs()).toEqual([...rest, 'Everyone']);
  expect(lists().some((call) => call.includes('--all'))).toBe(false);
  await click(tab('Everyone'));
  expect(lists().at(-1)).toEqual(['--json', 'prs', '--project', 'storefront', '--all', '--done']);
  expect(tabs()).toEqual([...rest, 'Everyone16']);
  expect(byTestId('queue-row')).toHaveLength(ROWS.length + 1);
  expect(row(70)).toBeDefined();
  await choose(document.querySelector<HTMLElement>('#reviews-project') ?? undefined, 'atlas-api');
  expect(views).toEqual([{ kind: 'reviews', project: 'atlas-api' }]);
});

test('the list reads itself every 15 minutes, and on coming back once it is 2 minutes old', async () => {
  vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'Date'], now: NOW });
  try {
    const { lists } = await reviews();
    expect(lists()).toHaveLength(1);
    const focus = () => act(async () => void window.dispatchEvent(new Event('focus')));

    // Back to the window at once: the list is fresh, so no read.
    await focus();
    expect(lists()).toHaveLength(1);
    await act(async () => void vi.advanceTimersByTime(PRS_STALE_MS));
    await focus();
    expect(lists()).toHaveLength(2);

    await act(async () => void vi.advanceTimersByTime(PRS_EVERY_MS));
    expect(lists()).toHaveLength(3);
  } finally {
    vi.useRealTimers();
  }
});
