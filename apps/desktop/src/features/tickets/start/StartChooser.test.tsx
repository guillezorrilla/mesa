// @vitest-environment happy-dom
import { beforeEach, expect, test } from 'vitest';
import {
  button,
  click,
  deferred,
  envelope,
  failure,
  fakeBridge,
  pick,
  press,
  renderWithMesa,
} from '@/lib/testing';
import { StartChooser } from './StartChooser';
import type { StartTicket } from './startTicket';

beforeEach(() => localStorage.clear());

const PROJECTS = ['lantern-cove', 'basalt'].map((name) => ({
  name,
  label: name,
  path: `/src/${name}`,
  exists: true,
  hidden: false,
})) as unknown as Parameters<typeof StartChooser>[0]['projects'];
const LC_2: StartTicket = {
  key: 'LC-2',
  id: 'jira:LC-2',
  site: 'cloud-1',
  provider: 'jira',
  url: 'https://lantern-cove.example/browse/LC-2',
  summary: 'Show the next high tide',
  mine: false,
  scope: 'jira:cloud-1/10001',
};
const DEFAULTS = {
  notes: false,
  assign: true,
  progress: false,
  start: 'worktree',
  kind: 'investigate',
};

/** The chooser on LC-2, whose scope last started in basalt; or with `ticket` null, on lantern-cove. */
async function choose(
  answers: Record<string, (args: string[]) => unknown> = {},
  ticket: StartTicket | null = LC_2,
) {
  const started: string[] = [];
  let closed = 0;
  const { bridge, calls } = fakeBridge({
    'tickets last-project': () => envelope({ scope: LC_2.scope, project: 'basalt' }),
    'tickets defaults': () => envelope(DEFAULTS),
    'tickets assign': () => envelope({ key: 'LC-2', assignee: 'Rowan Tide', receipt: null }),
    'tickets progress': () => envelope({ key: 'LC-2', status: 'Doing', receipt: null }),
    import: () => envelope({ project: 'basalt', items: [], receipt: null }),
    'import goal': () =>
      envelope({ source: 'jira', id: 'LC-2', title: 'LC-2', goal: 'Work on it' }),
    open: () => envelope({ id: 'bbbbbbbb', project: 'basalt', receipt: null }),
    ...answers,
  });
  const byTestId = await renderWithMesa(
    <StartChooser
      projects={PROJECTS}
      {...(ticket ? { ticket } : { project: 'lantern-cove' })}
      onStarted={(id) => started.push(id)}
      onClose={() => closed++}
    />,
    bridge,
  );
  const chooser = byTestId('start-chooser')[0] as HTMLElement;
  const row = (name: string) =>
    [...chooser.querySelectorAll<HTMLElement>('button')].find((each) =>
      each.textContent?.startsWith(name),
    );
  return {
    chooser,
    row,
    started,
    closed: () => closed,
    check: (name: string) =>
      chooser.querySelector<HTMLElement>(`[role="checkbox"][aria-label="${name}"]`) ?? undefined,
    checks: () =>
      [...chooser.querySelectorAll('[role="checkbox"]')].map((each) => [
        each.getAttribute('aria-label'),
        each.getAttribute('aria-checked') === 'true',
      ]),
    /** What was run that changes anything, or keeps the project. */
    ran: () =>
      calls
        .map((args) => args.slice(1).join(' '))
        .filter((words) => /^(tickets (assign|progress|last-project)|import|open)/.test(words)),
  };
}
const items = () => [...document.querySelectorAll('[cmdk-item]')];

test("a ticket starts in its scope's last project with that project's saved defaults, then keeps the one picked", async () => {
  const { chooser, row, ran, started, checks } = await choose();
  expect(chooser.querySelector('h2')?.textContent).toBe('LC-2Show the next high tide');
  expect(row('Project')?.textContent).toContain('basaltlast used');
  expect(checks()).toEqual([
    ['Worktree', true],
    ['Include ticket', true],
    ['Move to In progress', false],
  ]);
  expect(chooser.querySelectorAll('input:not([aria-hidden])')).toHaveLength(0);

  await pick(row('Project'), 'lantern-cove');
  expect(row('Project')?.textContent).not.toContain('last used');
  await click(button('Start session'));
  expect(ran()).toEqual([
    'tickets last-project -- jira:cloud-1/10001',
    'tickets assign --site=cloud-1 -- jira:LC-2',
    'import --project lantern-cove --no-notes -- https://lantern-cove.example/browse/LC-2',
    'import goal --project lantern-cove --as=investigate -- LC-2',
    'open --from=LC-2 --exact-goal --no-parent --goal=Work on it --worktree -- lantern-cove',
    'tickets last-project -- jira:cloud-1/10001 lantern-cove',
  ]);
  expect(started).toEqual(['bbbbbbbb']);
});

test('the checkboxes start with what the project saved, and change one start', async () => {
  const { check, checks, ran } = await choose({
    'tickets defaults': () => envelope({ ...DEFAULTS, progress: true, start: 'checkout' }),
    'tickets progress': () => failure('Jira needs reconnecting to allow this', 'invalid_config'),
  });
  expect(checks()).toEqual([
    ['Worktree', false],
    ['Include ticket', true],
    ['Move to In progress', true],
  ]);
  await click(check('Worktree'));
  expect(check('Worktree')?.getAttribute('aria-description')).toBe(
    'Its own folder and branch, named from LC-2',
  );
  await click(check('Include ticket'));
  await click(button('Start session'));
  // The move that failed is told, and the session starts all the same.
  expect(document.body.textContent).toContain('Jira needs reconnecting to allow this');
  expect(ran().slice(1)).toEqual([
    'tickets assign --site=cloud-1 -- jira:LC-2',
    'tickets progress --site=cloud-1 -- jira:LC-2',
    'open --no-parent --branch=lc-2-show-the-next-high-tide -- basalt',
    'tickets last-project -- jira:cloud-1/10001 basalt',
  ]);
});

test('P and A open the pickers, Escape closes the picker and then the dialog, and Enter starts once', async () => {
  const opening = deferred();
  const { chooser, started, closed, ran } = await choose({ open: () => opening.promise });
  for (const key of ['p', 'a']) {
    await press(chooser, key);
    expect(items().length).toBeGreaterThan(1);
    // A letter typed in the picker's search is the search's.
    const search = document.querySelector<HTMLInputElement>('[cmdk-input]');
    expect(search?.value).toBe('');
    await press(search, 'Escape');
    expect(items()).toHaveLength(0);
    expect(closed()).toBe(0);
  }
  await press(chooser, 'Enter');
  await press(chooser, 'Enter');
  expect(ran().filter((words) => words.startsWith('open'))).toHaveLength(1);
  const start = button('Starting...');
  expect(start?.getAttribute('aria-busy')).toBe('true');
  await press(chooser, 'Escape');
  expect(closed()).toBe(0);
  opening.resolve(envelope({ id: 'bbbbbbbb', project: 'basalt', receipt: null }));
  await expect.poll(() => started).toEqual(['bbbbbbbb']);
  await press(chooser, 'Escape');
  expect(closed()).toBe(1);
});

test('a start that fails keeps the chooser open and remembers no project', async () => {
  const { started, ran } = await choose({ open: () => failure('tmux is not running', 'internal') });
  await click(button('Start session'));
  expect(document.body.textContent).toContain('tmux is not running');
  expect(started).toEqual([]);
  expect(ran().filter((words) => words.startsWith('tickets last-project'))).toHaveLength(1);
  expect(button('Start session')?.hasAttribute('disabled')).toBe(false);
});

test('ticket settings that could not be read say so, and are read again', async () => {
  let reads = 0;
  await choose({
    'tickets defaults': () =>
      reads++ ? envelope(DEFAULTS) : failure('tickets.yaml is not valid', 'invalid_config'),
  });
  expect(button('Start session')?.hasAttribute('disabled')).toBe(true);
  await click(button('Try again'));
  expect(button('Try again')).toBeUndefined();
  expect(button('Start session')?.hasAttribute('disabled')).toBe(false);
});

test('with nothing remembered a project must be picked, and GitHub has no status to move to', async () => {
  const { row, checks } = await choose(
    { 'tickets last-project': () => envelope({ scope: 'github:tide-co/quay', project: null }) },
    { ...LC_2, provider: 'github', key: 'tide-co/quay#12', scope: 'github:tide-co/quay' },
  );
  expect(button('Start session')?.hasAttribute('disabled')).toBe(true);
  expect(checks().map(([name]) => name)).toEqual(['Worktree', 'Include ticket']);
  await pick(row('Project'), 'basalt');
  expect(button('Start session')?.hasAttribute('disabled')).toBe(false);
});

test('with no ticket it starts in its project, with no ticket rows', async () => {
  const { chooser, check, checks, ran } = await choose({}, null);
  expect(chooser.querySelector('h2')?.textContent).toBe('New session');
  expect(checks()).toEqual([['Worktree', true]]);
  await click(check('Worktree'));
  await click(button('Start session'));
  expect(ran()).toEqual(['open --no-parent -- lantern-cove']);
});
