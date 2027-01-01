// @vitest-environment happy-dom
import type { Bot, PrList, ProjectRow, SessionState, TreeRow } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import {
  click,
  envelope,
  failure,
  fakeBridge,
  fill,
  labelled,
  managedRow,
  menuItems,
  openMore,
  PROJECTS,
  prRow,
  renderWithMesa,
  testBot,
} from '@/lib/testing';
import { App } from '../App';

beforeEach(() => localStorage.clear());

const project = (name: string): ProjectRow => ({
  ...(PROJECTS[1] as ProjectRow),
  name,
  label: name,
  path: `/src/${name}`,
});
const NAMES = ['amber', 'basalt', 'cedar', 'dune', 'ember', 'fjord', 'grove'];
const inState = (id: string, name: string, state: SessionState, extra: Partial<TreeRow> = {}) =>
  managedRow(id, {
    project: name,
    lastState: { state, confidence: 1, at: '2026-09-25T12:00:00.000Z', source: 'hook' },
    ...(extra as object),
  });

async function sidebar(sessions: TreeRow[], bots: Bot[] = [], names = NAMES, pinned?: string) {
  // An invented PR on an invented project, which asks for my review.
  const pr = prRow({ project: 'amber' });
  const { bridge } = fakeBridge({
    projects: () => envelope(names.map((name) => ({ ...project(name), pinned: name === pinned }))),
    sessions: () => envelope(sessions),
    'bots list': () => envelope(bots),
    'bots groups': () => envelope({ groups: [] }),
    'prs show': () => failure('no such pull request'),
    prs: () => envelope({ prs: [pr], blocked: [], problems: [], quiet: [] } satisfies PrList),
  });
  return renderWithMesa(<App />, bridge);
}

const labels = (rows: HTMLElement[]) => rows.map((row) => row.getAttribute('aria-label'));

test('Search and the places stay out of the scroll that holds the bots and the projects', async () => {
  const byTestId = await sidebar([], [testBot('scout')]);
  const [scroll] = byTestId('sidebar-scroll');
  const [top] = byTestId('sidebar-top');
  expect(labels([...(top?.querySelectorAll<HTMLElement>('nav button') ?? [])])).toEqual([
    'Tasks',
    'Reviews, 1 waiting',
    'Automations',
    'Cloud logs',
    'API Studio, Beta',
  ]);
  expect(byTestId('nav-api')[0]?.querySelector('[data-slot="badge"]')?.textContent).toBe('Beta');
  expect(top?.contains(byTestId('search-trigger')[0] ?? null)).toBe(true);
  expect(scroll?.contains(top ?? null)).toBe(false);
  expect(scroll?.contains(byTestId('sidebar-bot')[0] ?? null)).toBe(true);
  expect(byTestId('sidebar-project')).toHaveLength(NAMES.length);
  expect(byTestId('sidebar-project').every((row) => scroll?.contains(row))).toBe(true);
});

test('each place opens its screen, from the rows, the rail and More', async () => {
  const byTestId = await sidebar([]);
  for (const collapsed of [false, true]) {
    if (collapsed) await click(labelled('Collapse sidebar'));
    await click(byTestId('nav-reviews')[0]);
    expect(byTestId('reviews-screen')[0]?.textContent).toContain('Trim the harbour map tiles');
    expect(byTestId('nav-reviews')[0]?.getAttribute('aria-current')).toBe('page');
    await click(byTestId('nav-logs')[0]);
    expect(document.querySelector('button[aria-label="Query library"]')).not.toBeNull();
    await openMore('doctor');
    expect(byTestId('doctor-panel')).toHaveLength(1);
    await click(labelled('More'));
    expect(menuItems().map((item) => item.textContent?.trim())).toEqual([
      'Vault',
      'Doctor',
      'Shortcuts',
    ]);
    await click(labelled('More'));
    await click(byTestId('nav-tasks')[0]);
    expect(byTestId('tasks-screen')).toHaveLength(1);
  }
});

test('Reviews opened from a project stays on it past a pull request, until the sidebar opens the list', async () => {
  const byTestId = await sidebar([]);
  const narrowed = () => document.querySelector<HTMLSelectElement>('#reviews-project')?.value;
  await click(byTestId('sidebar-project')[0]);
  await click(byTestId('project-reviews-link')[0]);
  expect(narrowed()).toBe('amber');
  await click(byTestId('pr-row')[0]);
  await click(byTestId('nav-tasks')[0]);
  // Back on the pull request, and from it on its list as it was.
  await click(byTestId('nav-reviews')[0]);
  await click(byTestId('back-to-reviews')[0]);
  expect(narrowed()).toBe('amber');
  await click(byTestId('nav-reviews')[0]);
  expect(narrowed()).toBe('');
});

test('Crew stays folded when the sidebar switches to the rail and back', async () => {
  const byTestId = await sidebar([
    inState('coord001', 'amber', 'idle'),
    inState('child001', 'amber', 'working', { parent: 'coord001', parentNow: 'coord001' }),
  ]);
  await click(byTestId('sidebar-crew')[0]);
  await click(labelled('Collapse sidebar'));
  await click(labelled('Expand sidebar'));
  expect(byTestId('sidebar-crew')[0]?.getAttribute('aria-expanded')).toBe('false');
  expect(byTestId('sidebar-worker')).toHaveLength(0);
});

test('the rail shows the five most pressing projects, waiting first, and the rest behind +N', async () => {
  const byTestId = await sidebar([
    inState('aaaaaaaa', 'dune', 'working'),
    inState('bbbbbbbb', 'ember', 'idle'),
    inState('cccccccc', 'fjord', 'waiting-question'),
    inState('dddddddd', 'fjord', 'working'),
    inState('eeeeeeee', 'grove', 'failed'),
  ]);
  await click(labelled('Collapse sidebar'));
  expect(document.activeElement).toBe(labelled('Expand sidebar'));
  expect(labels(byTestId('nav-api'))).toEqual(['API Studio, Beta']);
  expect(labels(byTestId('rail-projects'))).toEqual([
    'fjord: 1 needs you',
    'grove: 1 failed',
    'dune: 1 working',
    'ember: 1 idle',
    'amber',
  ]);
  expect(byTestId('rail-projects')[0]?.textContent).toBe('FJ');
  expect(byTestId('project-state').map((dot) => dot.dataset.state)).toEqual([
    'waiting-question',
    'failed',
    'working',
    'idle',
  ]);
  // A project opens at the session that needs the person most.
  await click(byTestId('rail-projects')[0]);
  expect(byTestId('selected-session')[0]?.textContent).toContain('cccccccc');

  const [more] = byTestId('rail-more-projects');
  expect([more?.textContent, more?.getAttribute('aria-label')]).toEqual(['+2', '2 more projects']);
  await click(more);
  const options = () => [...document.querySelectorAll<HTMLElement>('[role="option"]')];
  expect(options().map((option) => option.textContent)).toEqual(['BAbasalt', 'CEcedar']);
  await fill(labelled('Filter projects') as HTMLInputElement, 'ced');
  expect(options().map((option) => option.textContent)).toEqual(['CEcedar']);
  await click(options()[0]);
  expect(byTestId('project-workspace')[0]?.textContent).toContain('/src/cedar');
});

test('the rail keeps the bots with their badges, the ones that need the person first', async () => {
  const bots = ['one', 'two', 'three', 'four', 'five', 'six'].map((name) => testBot(name));
  bots[2] = testBot('three', { paused: { at: '2026-12-15T09:00:00.000Z' } });
  const waiting = inState('aaaaaaaa', 'amber', 'waiting-permission', { bot: 'six', home: true });
  const byTestId = await sidebar([waiting], bots, NAMES.slice(0, 5));
  await click(labelled('Collapse sidebar'));
  const shown = byTestId('rail-bots');
  expect(shown).toHaveLength(5);
  expect(shown[0]?.getAttribute('aria-label')).toMatch(/^Six: /);
  expect(shown[0]?.querySelector('[role="img"][aria-label="Needs you"]')).not.toBeNull();
  expect(shown[3]?.querySelector('[role="img"][aria-label="Paused"]')).not.toBeNull();
  const [more] = byTestId('rail-more-bots');
  expect(more?.textContent).toBe('+1');
  // The filter reads names: every bot's id holds "bot".
  await click(more);
  expect(document.querySelectorAll('[role="option"]')).toHaveLength(1);
  await fill(labelled('Filter bots') as HTMLInputElement, 'bot');
  expect(document.querySelectorAll('[role="option"]')).toHaveLength(0);
  expect(byTestId('rail-more-projects')).toHaveLength(0);
});

test('the rail has a dot on +N when a bot behind it is unread', async () => {
  const bots = ['one', 'two', 'three', 'four', 'five', 'six'].map((name) => testBot(name));
  // The app opens on the first session, which reads it.
  const open = inState('aaaaaaaa', 'amber', 'idle');
  const finished = inState('bbbbbbbb', 'amber', 'idle', { bot: 'six', home: true, unread: true });
  const byTestId = await sidebar([open, finished], bots, NAMES.slice(0, 5));
  await click(labelled('Collapse sidebar'));
  const [more] = byTestId('rail-more-bots');
  expect(more?.getAttribute('aria-label')).toBe('1 more bots, unread');
  expect(more?.querySelector('[data-testid="bot-unread"]')).not.toBeNull();
});

test('a pinned project has a pin beside its name', async () => {
  const byTestId = await sidebar([], [], NAMES, 'cedar');
  const pins = byTestId('sidebar-project').map((row) =>
    row.querySelector('[aria-label="Pinned"]') ? row.textContent : undefined,
  );
  expect(pins.filter(Boolean)).toEqual(['cedar']);
});

test("a project's arrow folds it, its name opens its page, and its header has its actions and +", async () => {
  const byTestId = await sidebar([inState('aaaaaaaa', 'amber', 'working')]);
  const [fold] = byTestId('sidebar-project-fold');
  await click(fold);
  expect(fold?.getAttribute('aria-expanded')).toBe('false');
  expect(byTestId('sidebar-session')).toHaveLength(0);
  expect(byTestId('project-workspace')).toHaveLength(0);
  await click(byTestId('sidebar-project')[0]);
  expect(byTestId('project-workspace')[0]?.textContent).toContain('/src/amber');
  expect(byTestId('sidebar-project')[0]?.getAttribute('aria-current')).toBe('page');
  expect(labelled('New session in amber')).toBeDefined();
  await click(labelled('Actions for amber'));
  expect(menuItems().map((item) => item.textContent)).toContain('Pin project');
});
