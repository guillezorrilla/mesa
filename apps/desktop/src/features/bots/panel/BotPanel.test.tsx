// @vitest-environment happy-dom
import type { Bot, BotDetail, BotItem, TreeRow } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { SidePane } from '@/features/sessions/pane/SidePane';
import { useSidePane } from '@/features/sessions/pane/useSidePane';
import { useSidePanel } from '@/features/sessions/pane/useSidePanel';
import {
  choose,
  click,
  envelope,
  fakeBridge,
  fakePlatform,
  fill,
  itemGroups,
  managedRow,
  NO_RUNS,
  PROJECTS,
  press,
  renderWithMesa,
  testBot,
  testBotDetail,
  testItem,
} from '@/lib/testing';
import { BotDialogs } from '../BotDialogs';
import { BotsContext, useBots } from '../useBots';

beforeEach(() => localStorage.clear());

const NO_CREW = { send: () => {}, stop: () => {}, select: () => {}, setupsOf: () => [] };
const scout = testBot('scout', { project: 'lantern-cove' });
const home = managedRow('aaaaaaaa', { bot: 'scout', home: true });
const worker = managedRow('bbbbbbbb', { bot: 'scout', parent: 'aaaaaaaa', goal: 'Fix the clock' });
const gate = {
  id: 'g-1',
  task: 't-41',
  question: 'Wait 100 ms?',
  options: ['Yes', 'No'],
  recommend: 'No',
  at: '2026-12-15T09:00:00.000Z',
};

/** The side pane of `selected`, with the app's dialogs, over `bot` and its work. */
async function show(
  of: {
    bot?: Bot;
    detail?: Partial<BotDetail>;
    items?: BotItem[];
    sessions?: TreeRow[];
    selected?: string;
  } = {},
  answers: Parameters<typeof fakeBridge>[0] = {},
  platform: Parameters<typeof renderWithMesa>[2] = undefined,
) {
  const { bot = scout, sessions = [home], selected = 'aaaaaaaa' } = of;
  const { bridge, calls } = fakeBridge({
    'bots list': () => envelope([bot]),
    'bots show': () => envelope(testBotDetail(bot, of.detail)),
    'bots items': () => envelope(itemGroups(bot.name, of.items ?? [])),
    'bots proposals': () => envelope([]),
    reports: () => envelope({ enabled: true, reports: [], questions: [] }),
    'automations status': () => envelope({ loaded: true, installed: true, runs: [] }),
    ...answers,
  });
  function Screen() {
    const bots = useBots({ sessions, navigateLatest: () => {} });
    return (
      <BotsContext value={bots}>
        <Pane />
        <BotDialogs projects={PROJECTS} />
      </BotsContext>
    );
  }
  function Pane() {
    const side = useSidePanel(selected);
    const view = useSidePane({ row: sessions.find(({ id }) => id === selected), side });
    return (
      <SidePane
        view={view}
        rows={sessions}
        panes={side.panes}
        selectedSession={selected}
        crew={NO_CREW}
      />
    );
  }
  const byTestId = await renderWithMesa(<Screen />, bridge, platform);
  const asked = (command: string) =>
    calls
      .filter((args) => args.slice(1).join(' ').startsWith(command))
      .map((args) => args.slice(1));
  return { byTestId, asked };
}
const named = (label: string) =>
  document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;
const button = (text: string, within: ParentNode = document) =>
  [...within.querySelectorAll<HTMLElement>('button, [role^="menuitem"]')].find((each) =>
    each.textContent?.trim().startsWith(text),
  );
const panel = () => named("Scout's panel");
const group = (name: string) => document.querySelector<HTMLElement>(`[data-group="${name}"]`);

test("a bot's chat opens with its panel, first in the switch by its name", async () => {
  await show({ sessions: [home, worker] });
  expect(panel()).toBeDefined();
  const first = named('Side panels')?.querySelector('button');
  expect(first?.textContent).toBe('Scout');
  expect(first?.querySelector('[data-testid="bot-avatar"]')).not.toBeNull();
});

test("its worker's pane has the panel behind its key, and another session's has none", async () => {
  await show({ sessions: [home, worker], selected: 'bbbbbbbb' });
  expect(panel()).toBeUndefined();
  await press(document.body, 'o', { metaKey: true, shiftKey: true });
  expect(panel()).toBeDefined();
  document.body.innerHTML = '';
  await show({ sessions: [managedRow('cccccccc')], selected: 'cccccccc' });
  await press(document.body, 'o', { metaKey: true, shiftKey: true });
  expect(panel()).toBeUndefined();
  expect(named('Scout')).toBeUndefined();
});

test('its items are in four groups, the last two folded, and the filter leaves the picked ones', async () => {
  const closed = Array.from({ length: 14 }, (_, at) =>
    testItem(at + 1, `Closed ${at + 1}`, { group: 'closed', state: 'succeeded' }),
  );
  const items = [
    testItem(40, 'Shorten the release notes', {
      group: 'inProgress',
      state: 'running',
      unread: true,
    }),
    testItem(42, 'Draw the chart in metres'),
    ...closed,
  ];
  const { asked } = await show(
    { items },
    {
      'bots items': (args) => {
        const all = itemGroups('scout', items);
        return envelope(args.includes('--all') ? { ...all, closed } : all);
      },
    },
  );
  expect(group('Needs you')?.textContent).toContain('Nothing needs you');
  expect(group('In progress')?.querySelector('li')?.textContent).toContain('#40Shorten');
  expect(group('In progress')?.querySelector('[aria-label="New"]')).not.toBeNull();
  expect(group('Planned')?.querySelectorAll('li')).toHaveLength(0);
  await click(button('Planned', group('Planned') ?? document));
  expect(group('Planned')?.querySelector('[aria-label="Planned"]')).not.toBeNull();
  await click(button('Closed', group('Closed') ?? document));
  expect(group('Closed')?.querySelectorAll('li')).toHaveLength(12);
  await click(button('Show more'));
  expect(group('Closed')?.querySelectorAll('li')).toHaveLength(14);
  expect(asked('bots items --all')).toHaveLength(1);
  await click(named('Filter groups'));
  await click(button('Planned', document.querySelector('[role="menu"]') ?? document));
  expect(group('Closed')).toBeNull();
  expect(group('Planned')).not.toBeNull();
});

test('a gate is answered on its card, by an option or in the words of the person', async () => {
  const items = [
    testItem(41, 'Pay button ignores the first tap', {
      group: 'needsYou',
      state: 'blocked',
      needs: [{ kind: 'gate', gate }],
    }),
  ];
  const { byTestId, asked } = await show(
    { items },
    { 'gates resolve': () => envelope({ ...gate, option: 'No' }) },
  );
  expect(byTestId('bot-counts')[0]?.textContent).toBe('1 needs you');
  const card = named('#41 Pay button ignores the first tap');
  expect(button('No', card)?.textContent).toContain('Recommended');
  await click(button('No', card));
  expect(asked('gates resolve')).toEqual([['gates', 'resolve', 'g-1', '--', 'No']]);
  await click(button('Type your answer', card));
  const box = card?.querySelector('input');
  await fill(box, 'Only on iOS');
  await click(button('Send', card));
  expect(asked('gates resolve')[1]).toEqual([
    'gates',
    'resolve',
    '--own-words',
    'g-1',
    '--',
    'Only on iOS',
  ]);
});

test("a worker's question of no item is a card too, answered through its parent's inbox", async () => {
  const question = {
    id: 'q-1',
    parent: 'aaaaaaaa',
    child: 'bbbbbbbb',
    childName: 'Tide worker',
    text: 'Safari only?',
    at: '2026-12-15T09:00:00.000Z',
  };
  const { asked } = await show(
    {},
    {
      reports: () => envelope({ enabled: true, reports: [], questions: [question] }),
      'reports reply': () => envelope({ ...question, answer: 'Yes' }),
    },
  );
  const card = named('Tide worker asks');
  expect(card?.textContent).toContain('It belongs to no item');
  await fill(card?.querySelector('input'), 'Yes');
  await click(button('Send', card));
  expect(asked('reports reply')).toHaveLength(1);
});

test('without a goal it is not proactive; with one, its Heartbeat and check-ins are set in place', async () => {
  await show();
  expect((named('Heartbeat') as HTMLButtonElement).disabled).toBe(true);
  expect(panel()?.textContent).toContain('Give it a goal first');
  document.body.innerHTML = '';
  const goal = { id: 'g1', text: 'No flaky test', state: 'active' as const, milestones: [] };
  const heartbeat = {
    on: true,
    every: '4h',
    next: null,
    last: { status: 'skipped' as const, at: new Date().toISOString(), reason: 'busy' },
    weeklyCost: { wakes: 42, tokens: 9000, estimatedCostUsd: 1.2 },
  };
  const off = { ...NO_RUNS, on: false };
  const proactive = { heartbeat, daily: off, weekly: off, monthly: off };
  const { asked } = await show(
    { detail: { goals: [goal], proactive } },
    {
      'bots heartbeat': () => envelope({ bot: 'scout', proactive }),
      'bots checkins': () => envelope({ bot: 'scout', proactive }),
    },
  );
  expect(panel()?.textContent).toContain('skipped, busy · $1.20 a week');
  await choose(named('Heartbeat interval'), '2h');
  await click(named('Weekly check-in'));
  expect(asked('bots heartbeat')).toEqual([
    ['bots', 'heartbeat', '--every=2h', '--', 'scout', 'on'],
  ]);
  expect(asked('bots checkins')).toEqual([['bots', 'checkins', '--weekly=monday', '--', 'scout']]);
});

test('its rules read as sentences with a switch, and Add makes one that asks it', async () => {
  const rule = {
    name: 'morning-digest',
    project: 'lantern-cove',
    enabled: true,
    when: 'cron' as const,
    cron: '0 9 * * *',
    run: 'ask' as const,
    bot: 'scout',
    prompt: 'What changed?',
    guardrail: 'allow' as const,
    ...NO_RUNS,
  };
  const { byTestId, asked } = await show(
    { detail: { rules: [rule] } },
    {
      'automations disable': () => envelope(rule),
      'automations add': () => envelope(rule),
      projects: () => envelope(PROJECTS),
    },
  );
  expect(panel()?.textContent).toContain('Every day at 09:00, ask scout, runs without asking');
  await click(named('morning-digest'));
  expect(asked('automations disable')).toHaveLength(1);
  await click(button('Add'));
  expect(named('Action')).toBeUndefined();
  await fill('automation-name', 'tides');
  await fill('automation-cron', '0 8 * * *');
  await fill('automation-prompt', 'Read the tides');
  await click(byTestId('automation-add')[0]);
  const added = asked('automations add')[0]?.find((arg) => arg.startsWith('{')) ?? '{}';
  expect(JSON.parse(added)).toEqual({
    name: 'tides',
    project: 'lantern-cove',
    enabled: true,
    when: 'cron',
    cron: '0 8 * * *',
    run: 'ask',
    bot: 'scout',
    prompt: 'Read the tides',
    guardrail: 'allow',
  });
});

test('the usage line opens its card, by period', async () => {
  const bot = { ...scout, budgetUsdPerWeek: 8, cost7dUsd: 3.1 };
  const { asked } = await show(
    { bot },
    {
      'bots usage': (args) =>
        envelope({
          bot: 'scout',
          days: Number(args.find((arg) => arg.startsWith('--days='))?.slice(7)),
          input: 1200,
          output: 300,
          cacheRead: 90000,
          cacheWrite: null,
          estimatedCostUsd: 3.1,
          excluded: 0,
          turns: 12,
          lastUsed: new Date().toISOString(),
          models: [{ model: 'claude-opus-5-5', totals: { estimatedCostUsd: 3.1 } }],
        }),
    },
  );
  expect(panel()?.textContent).toContain('$3.10 of $8.00 this week');
  await click(button('Usage'));
  const card = document.querySelector('[data-slot="popover-content"]');
  expect(card?.textContent).toContain('claude-opus-5-5$3.10');
  await click(button('30 days'));
  expect(asked('bots usage').map((args) => args[2])).toEqual(['--days=7', '--days=30']);
});

test('pausing says who still runs and leaves them by default; paused, what waits is first', async () => {
  const row = { ...worker, lastState: { ...worker.lastState, state: 'working' as const } };
  const { byTestId, asked } = await show(
    { sessions: [home, row] },
    { 'bots pause': () => envelope({ items: [{ name: 'scout', ok: true, result: {} }] }) },
  );
  await click(named('Scout menu'));
  await click(button('Pause'));
  expect(byTestId('pause-bot-dialog')[0]?.textContent).toContain('1 worker is still running');
  await click(byTestId('pause-bot')[0]);
  expect(asked('bots pause')).toEqual([['bots', 'pause', '--', 'scout']]);
  expect(byTestId('pause-bot-dialog')).toHaveLength(0);
  document.body.innerHTML = '';
  const at = new Date().toISOString();
  const waiting = [
    { kind: 'message' as const, text: 'Look at the tides', from: 'person', since: at },
    { kind: 'run' as const, text: 'What changed?', from: 'morning-digest', since: at },
  ];
  const paused = await show(
    { bot: { ...scout, paused: { at } }, detail: { paused: { at }, waiting } },
    { 'bots resume': () => envelope({ items: [{ name: 'scout', ok: true, result: {} }] }) },
  );
  expect(named('Paused')?.textContent).toContain('1 message and 1 run wait.');
  expect(document.querySelector('[data-group]')?.getAttribute('data-group')).toBe(
    'Waiting for Resume',
  );
  await click(button('Resume'));
  expect(paused.asked('bots resume')).toHaveLength(1);
});

test('export shows what the file holds before it is written to the picked folder', async () => {
  const contents = {
    name: 'scout',
    purpose: 'Keeps CI green',
    goals: [{ text: 'No flaky test', state: 'active', milestones: [] }],
    rules: [],
    checkIns: {},
    agent: 'claude',
    skills: [],
    lessons: [],
  };
  const { byTestId, asked } = await show(
    {},
    {
      'bots export': (args) =>
        envelope({ bot: 'scout', file: 'x', contents, written: args.includes('--yes') }),
    },
    { ...fakePlatform(), pickFolder: async () => '/tmp/out' },
  );
  await click(named('Scout menu'));
  await click(button('Export'));
  expect(named('What is in the file')?.textContent).toContain('No flaky test (0 milestones)');
  expect(asked('bots export').every((args) => args.includes('--check'))).toBe(true);
  await click(byTestId('export-bot')[0]);
  expect(asked('bots export').at(-1)).toEqual([
    'bots',
    'export',
    '--out=/tmp/out/scout.bot.json',
    '--yes',
    '--',
    'scout',
  ]);
});
