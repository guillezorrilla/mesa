// @vitest-environment happy-dom
import { beforeEach, expect, test } from 'vitest';
import {
  choose,
  click,
  envelope,
  fakePlatform,
  fill,
  itemGroups,
  managedRow,
  NO_RUNS,
  PROJECTS,
  pick,
  press,
  testItem,
} from '@/lib/testing';
import {
  button,
  group,
  home,
  named,
  openPage,
  panel,
  scout,
  showPanel as show,
  worker,
} from './panelTesting';

beforeEach(() => localStorage.clear());

const gate = {
  id: 'g-1',
  task: 't-41',
  question: 'Wait 100 ms?',
  options: ['Yes', 'No'],
  recommend: 'No',
  at: '2026-12-15T09:00:00.000Z',
};

test("a bot's chat opens with its panel, first in the switch by its name", async () => {
  await show({ sessions: [home, worker] });
  expect(panel()).toBeDefined();
  const first = named('Side panels')?.querySelector('button');
  expect(first?.getAttribute('aria-label')).toBe('Scout');
  expect(first?.getAttribute('aria-selected')).toBe('true');
  expect(named('Shown in the column')?.getAttribute('aria-orientation')).toBe('horizontal');
  expect(first?.querySelector('[data-testid="bot-avatar"]')).not.toBeNull();
});

test('a separate chat opens with its panel too', async () => {
  const chat = managedRow('eeeeeeee', { bot: 'scout', botChat: true, name: 'Tide sources' });
  await show({ sessions: [home, chat], selected: 'eeeeeeee' });
  expect(panel()).toBeDefined();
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

test('its items are in groups, none of them empty, and the filter leaves the picked ones', async () => {
  const closed = Array.from({ length: 14 }, (_, at) =>
    testItem(at + 1, `Closed ${at + 1}`, { group: 'closed', state: 'succeeded' }),
  );
  const items = [
    testItem(40, 'Shorten the release notes', {
      group: 'inProgress',
      state: 'running',
      unread: true,
      workers: [{ id: 'bbbbbbbb', name: null, state: 'working' }],
    }),
    testItem(39, 'Count the buoys', { group: 'inProgress', state: 'running' }),
    testItem(42, 'Draw the chart in metres'),
    testItem(43, 'High tide alert', { group: 'findings', itemKind: 'finding' }),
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
  expect(group('Needs you')).toBeNull();
  // The ring turns only while a worker is at it.
  const turns = [...(group('In progress')?.querySelectorAll('[aria-label="In progress"]') ?? [])];
  expect(turns.map((ring) => ring.classList.contains('motion-safe:animate-spin'))).toEqual([
    true,
    false,
  ]);
  expect(group('In progress')?.querySelector('li')?.textContent).toContain('#40Shorten');
  expect(group('In progress')?.querySelector('[aria-label="New"]')).not.toBeNull();
  expect(group('Planned')?.querySelector('[aria-label="Planned"]')).not.toBeNull();
  expect(group('Findings')?.textContent).toContain('High tide alert');
  expect(group('Findings')?.textContent).toContain('None of these starts work');
  expect(group('Planned')?.textContent).not.toContain('High tide alert');
  expect(group('Closed')?.querySelectorAll('li')).toHaveLength(3);
  await click(button('Show 11 more'));
  expect(group('Closed')?.querySelectorAll('li')).toHaveLength(14);
  expect(asked('bots items --all')).not.toHaveLength(0);
  await click(named('Filter groups'));
  await click(button('Planned', document.querySelector('[role="menu"]') ?? document));
  expect(group('Closed')).toBeNull();
  expect(group('Findings')).toBeNull();
  expect(group('Planned')).not.toBeNull();
});

test('Home shows what each session at work does now, on an item or not, and opens it', async () => {
  const lastState = { ...worker.lastState, state: 'working' as const };
  const idle = { ...lastState, state: 'idle' as const };
  const progress = (text: string) => ({ at: lastState.at, text });
  const sessions = [
    { ...home, lastState, lastReply: { at: lastState.at, text: 'All done' } },
    { ...worker, lastState, progress: progress('Reading the clock') },
    managedRow('cccccccc', {
      bot: 'scout',
      parent: 'aaaaaaaa',
      goal: 'On an item',
      lastState,
      progress: progress('Cutting the notes'),
    }),
    managedRow('dddddddd', {
      bot: 'scout',
      parent: 'aaaaaaaa',
      goal: 'At rest',
      lastState: idle,
    }),
    managedRow('eeeeeeee', {
      bot: 'scout',
      name: 'Slack: Ana',
      slack: { channel: 'C1', thread: '1.1' },
      lastState,
    }),
  ];
  // The clock's worker was on both items before, and is on neither now.
  const before = { id: 'bbbbbbbb', name: null, state: 'working' as const };
  const items = [
    testItem(40, 'Shorten the release notes', {
      group: 'inProgress',
      state: 'running',
      workers: [before, { id: 'cccccccc', name: null, state: 'working' }],
      worker: 'cccccccc',
    }),
    // Tried before, and to be done again.
    testItem(41, 'Oil the hinge', { group: 'inProgress', state: 'queued', workers: [before] }),
    testItem(39, 'Count the buoys', { group: 'closed', state: 'succeeded', workers: [before] }),
  ];
  const { views, runs } = await show({ sessions, items });
  const rows = [...(group('In progress')?.querySelectorAll<HTMLElement>('li button') ?? [])];
  expect(rows.map((row) => row.getAttribute('title'))).toEqual([
    'Shorten the release notes',
    'Oil the hinge',
    'Home chat',
    'Fix the clock',
    'Slack: Ana',
  ]);
  expect(rows[0]?.textContent).toContain('Cutting the notes');
  expect(rows[2]?.textContent).not.toContain('All done');
  expect(rows[3]?.textContent).toContain('Reading the clock');
  await click(rows[3]);
  expect(views).toEqual([{ kind: 'session', id: 'bbbbbbbb' }]);
  await click(rows[2]);
  expect(runs).toEqual([['bbbbbbbb'], ['aaaaaaaa']]);
});

test('Home keeps a finished session in sight with its last words, unless an item has it', async () => {
  const lastState = { ...worker.lastState, state: 'idle' as const, at: new Date().toISOString() };
  const lastReply = { at: lastState.at, text: 'The clock runs again' };
  const other = managedRow('cccccccc', { bot: 'scout', goal: 'Count the buoys', lastState });
  const items = [
    testItem(39, 'Count the buoys', {
      group: 'closed',
      state: 'succeeded',
      workers: [{ id: 'cccccccc', name: null, state: 'idle' }],
    }),
  ];
  const { views } = await show({
    sessions: [{ ...home, lastState }, { ...worker, lastState, lastReply }, other],
    items,
  });
  const rows = group('Recent sessions')?.querySelectorAll('li button') ?? [];
  expect(rows).toHaveLength(1);
  expect(rows[0]?.textContent).toContain('The clock runs again');
  await click(rows[0] as HTMLElement);
  expect(views).toEqual([{ kind: 'session', id: 'bbbbbbbb' }]);
  expect(panel()?.textContent).not.toContain('Nothing is happening now');
});

test('an item the bot does itself says what its chat is on, which has no second row', async () => {
  const lastState = { ...home.lastState, state: 'working' as const };
  const progress = { at: lastState.at, text: 'Cutting the notes' };
  await show({
    sessions: [{ ...home, lastState, progress }],
    items: [testItem(40, 'Shorten the notes', { group: 'inProgress', state: 'running' })],
  });
  const rows = [...(group('In progress')?.querySelectorAll('li') ?? [])];
  expect(rows).toHaveLength(1);
  expect(rows[0]?.textContent).toContain('Cutting the notes');
});

test('what is at work shows also when the items cannot be read', async () => {
  const lastState = { ...worker.lastState, state: 'working' as const };
  await show(
    { sessions: [home, { ...worker, lastState }] },
    { 'bots items': () => ({ ok: false, error: { code: 'internal', message: 'not read' } }) },
  );
  expect(panel()?.textContent).toContain('Its items could not be read');
  expect(group('In progress')?.textContent).toContain('Fix the clock');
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

test("a question for a Slack thread's session is a card, and one for another session is not", async () => {
  const slack = { channel: 'C0COVE', thread: '1.1' };
  const asks = (id: string, parent: string) => ({
    id,
    parent,
    child: 'bbbbbbbb',
    childName: `${id} worker`,
    text: 'Safari only?',
    at: '2026-12-15T09:00:00.000Z',
  });
  const questions = [asks('Reef', 'cccccccc'), asks('Dune', 'dddddddd')];
  await show(
    { sessions: [home, managedRow('cccccccc', { bot: 'scout', slack }), managedRow('dddddddd')] },
    { reports: () => envelope({ enabled: true, reports: [], questions }) },
  );
  expect(named('Reef worker asks')).toBeDefined();
  expect(named('Dune worker asks')).toBeUndefined();
});

test('without a goal it is not proactive; with one, its Heartbeat and check-ins are set in place', async () => {
  const heartbeat = {
    on: true,
    every: '4h',
    next: null,
    last: { status: 'skipped' as const, at: new Date().toISOString(), reason: 'busy' },
    weeklyCost: { wakes: 42, tokens: 9000, estimatedCostUsd: 1.2 },
  };
  const off = { ...NO_RUNS, on: false };
  const proactive = { heartbeat, daily: off, weekly: off, monthly: off };
  await show({ detail: { goals: [], proactive } });
  await openPage('Schedule');
  expect((named('Heartbeat') as HTMLButtonElement).disabled).toBe(true);
  expect(named('Heartbeat')?.getAttribute('aria-checked')).toBe('false');
  expect(panel()?.textContent).toContain('Give it a goal first');
  document.body.innerHTML = '';
  const goal = { id: 'g1', text: 'No flaky test', state: 'active' as const, milestones: [] };
  const { asked } = await show(
    {
      detail: {
        goals: [goal],
        proactive,
        rules: [
          {
            ...NO_RUNS,
            name: 'scout monthly',
            project: 'lantern-cove',
            enabled: false,
            when: 'cron',
            cron: '30 12 1 * *',
            run: 'ask',
            bot: 'scout',
            preset: 'monthly',
            guardrail: 'allow',
          },
        ],
      },
    },
    {
      'automations enable': () => envelope({}),
      'bots heartbeat': () => envelope({ bot: 'scout', proactive }),
      'bots checkins': () => envelope({ bot: 'scout', proactive }),
    },
  );
  await openPage('Schedule');
  expect(button('Heartbeat')?.textContent).toBe('HeartbeatEvery 4 hours');
  await click(button('Heartbeat'));
  expect(panel()?.textContent).toContain('skipped, busy · $1.20 a week');
  await choose(named('Heartbeat interval'), '2h');
  expect(button('Monthly check-in')?.textContent).toContain('Day 1 of each month at 12:30 PM');
  await click(named('Monthly check-in'));
  expect(asked('automations enable')[0]).toContain('scout monthly');
  await click(named('Weekly check-in'));
  expect(asked('bots heartbeat')).toEqual([
    ['bots', 'heartbeat', '--every=2h', '--', 'scout', 'on'],
  ]);
  expect(asked('bots checkins')).toEqual([['bots', 'checkins', '--weekly=monday', '--', 'scout']]);
});

test('the rows of a paused bot say that it is paused, and no next run', async () => {
  const goal = { id: 'g1', text: 'No flaky test', state: 'active' as const, milestones: [] };
  const on = { ...NO_RUNS, on: true, next: new Date(Date.now() + 3_600_000).toISOString() };
  const proactive = { heartbeat: on, daily: on, weekly: on, monthly: on };
  const bot = { ...scout, paused: { at: '2026-12-15T09:00:00.000Z' } };
  await show({ bot, detail: { goals: [goal], proactive } });
  await openPage('Schedule');
  await click(button('Heartbeat'));
  expect(panel()?.textContent).toContain('Paused: nothing runs until you resume the bot.');
  expect(panel()?.textContent).not.toContain('Next ');
});

test('with no scheduler nothing looks on, and switching one on installs it first; a failing one shows', async () => {
  const goal = { id: 'g1', text: 'No flaky test', state: 'active' as const, milestones: [] };
  const last = { status: 'failed' as const, at: new Date().toISOString(), reason: 'no reply' };
  const on = { ...NO_RUNS, on: true };
  const off = { ...NO_RUNS, on: false };
  const proactive = { heartbeat: on, daily: { ...on, last }, weekly: off, monthly: off };
  const of = { detail: { goals: [goal], proactive } };
  let loaded = false;
  const status = () => envelope({ loaded, installed: loaded, runs: [] });
  const { asked, byTestId } = await show(of, {
    'automations status': status,
    'automations install': () => {
      loaded = true;
      return status();
    },
    'bots checkins': () => envelope({ bot: 'scout', proactive }),
  });
  await openPage('Schedule');
  expect(button('Heartbeat')?.textContent).toBe('HeartbeatEvery hour');
  const switchOf = (name: string) =>
    document.querySelector(`[role="switch"][aria-label="${name}"]`);
  expect(switchOf('Heartbeat')?.getAttribute('aria-checked')).toBe('false');
  expect(byTestId('scheduler-step')).toHaveLength(1);
  await click(named('Weekly check-in'));
  expect(asked('bots checkins')).toHaveLength(0);
  await click(button('Install and turn on'));
  expect(asked('automations install')).toHaveLength(1);
  expect(asked('bots checkins')).toHaveLength(1);
  expect(byTestId('scheduler-step')).toHaveLength(0);
  expect(switchOf('Heartbeat')?.getAttribute('aria-checked')).toBe('true');
  document.body.innerHTML = '';
  await show(of);
  await openPage('Schedule');
  expect(button('Daily check-in')?.textContent).toBe('Daily check-inFailed now');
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
  await openPage('Schedule');
  expect(button('morning-digest')?.textContent).toBe('morning-digestEvery day at 9:00 AM');
  await click(button('morning-digest'));
  expect(panel()?.textContent).toContain('Every day at 9:00 AM, ask scout, runs without asking');
  await click(named('morning-digest'));
  expect(asked('automations disable')).toHaveLength(1);
  await click(button('Add'));
  expect(named('Action')).toBeUndefined();
  await fill('automation-name', 'tides');
  await click(byTestId('change-schedule')[0]);
  await fill(named('Run at') as HTMLInputElement, '08:00');
  await click(button('Apply schedule'));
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

test('a monitor uses the bot connection and edits keep its switch off', async () => {
  const start = {
    name: 'scout Jenkins',
    project: 'lantern-cove',
    enabled: false,
    when: 'cron' as const,
    cron: '*/15 * * * 1-5',
    run: 'ask' as const,
    bot: 'scout',
    prompt: 'Watch failed builds',
    guardrail: 'allow' as const,
    monitor: {
      source: 'Jenkins' as const,
      response: 'investigate' as const,
      server: 'plugin:jenkins:jenkins',
    },
    ...NO_RUNS,
  };
  const { byTestId, asked } = await show(
    {
      detail: {
        home: 'aaaaaaaa',
        rules: [
          start,
          {
            ...start,
            name: 'Status check',
            monitor: {
              source: 'Jenkins',
              scope: 'mobile/main',
              check: 'status',
              response: 'report',
            },
            monitorStats: {
              method: 'status',
              sources: [
                {
                  source: 'Jenkins',
                  scope: 'mobile/main',
                  method: 'status',
                  result: 'build #8 SUCCESS',
                  reason: 'healthy',
                },
              ],
              sourceChecks: 96,
              skippedCalls: 96,
              dispatchedTurns: 0,
              manualTurns: 0,
              unavailableChecks: 0,
              maxTurnsPerDay: 96,
              reason: 'no actionable change',
              lastCheck: '2026-03-10T23:45:00Z',
            },
          },
        ],
      },
    },
    {
      projects: () => envelope(PROJECTS),
      chat: () =>
        envelope([
          {
            name: 'plugin:jenkins:jenkins',
            source: 'Session',
            status: 'Connected',
            disabled: false,
          },
          { name: 'invalid/server', source: 'Session', status: 'Connected', disabled: false },
        ]),
      'automations add': () => envelope(start),
      'automations edit': () => envelope(start),
    },
  );
  await openPage('Schedule');
  const next = () => click(byTestId('monitor-submit')[0]);
  await click(button('Status check'));
  expect(document.body.textContent).toContain('96 status checks');
  expect(document.body.textContent).toContain('96 agent calls skipped');
  expect(document.body.textContent).toContain('0 turns dispatched');
  expect(document.body.textContent).toContain('build #8 SUCCESS');
  await click(button('Status check'));
  await click(button('Add monitor'));
  await pick(document.getElementById('monitor-source'), 'Google Cloud');
  await choose(named('Check method for GCP'), 'status');
  expect(byTestId('monitor-dialog')[0]?.textContent).toContain('Agent on changes and recovery');
  await fill('monitor-watch', 'Check new incidents');
  await fill('monitor-scope', 'harbor/extra');
  expect(byTestId('monitor-submit')[0]?.hasAttribute('disabled')).toBe(true);
  expect(document.body.textContent).toContain('Use the scope format shown for GCP');
  await fill('monitor-scope', 'harbor');
  expect(byTestId('monitor-submit')[0]?.hasAttribute('disabled')).toBe(false);
  await fill('monitor-scope', '');
  await click(document.getElementById('monitor-add') ?? undefined);
  await fill(document.querySelector<HTMLInputElement>('[cmdk-input]'), 'Night Watch');
  const custom = [...document.querySelectorAll<HTMLElement>('[cmdk-item]')].find(
    (item) => item.textContent === 'Night Watch',
  );
  expect(custom).toBeDefined();
  await click(custom);
  expect(byTestId('monitor-dialog')[0]?.textContent).toContain(
    'Agent every check · Up to 96 agent turns',
  );
  await fill('monitor-scope-1', 'prod');
  await pick(document.getElementById('monitor-add'), 'Slack');
  await click(
    document.querySelector<HTMLElement>('[aria-label="Remove Slack source"]') ?? undefined,
  );
  await fill('monitor-channel', '#ops');
  expect(document.getElementById('monitor-server')?.textContent).not.toContain('invalid/server');
  await next();
  await next();
  await click(byTestId('change-schedule')[0]);
  await click(button('Weekly', named('Schedule type')));
  await click(button('Weekdays'));
  await fill(named('Run at') as HTMLInputElement, '06:00');
  await click(button('Apply schedule'));
  await click(button('Back', byTestId('monitor-dialog')[0]));
  await next();
  expect(byTestId('change-schedule')[0]?.textContent).toContain('Weekdays at 6:00 AM');
  expect(byTestId('monitor-dialog')[0]?.textContent).toContain(
    'Up to 1 agent turn per scheduled day',
  );
  await next();
  const sent = (cmd: string) =>
    JSON.parse(asked(cmd)[0]?.find((arg) => arg.startsWith('{')) ?? '{}');
  expect(sent('automations add')).toEqual({
    name: 'scout GCP',
    project: 'lantern-cove',
    enabled: true,
    when: 'cron',
    cron: '0 6 * * 1-5',
    run: 'ask',
    bot: 'scout',
    prompt: 'Check new incidents',
    guardrail: 'allow',
    monitor: {
      sources: [
        { source: 'GCP', channel: '#ops' },
        { source: 'Night Watch', scope: 'prod' },
      ],
      response: 'investigate',
    },
  });
  await click(button('scout Jenkins'));
  await click(button('Edit monitor'));
  expect(byTestId('monitor-dialog')[0]?.textContent).toContain('Connected');
  expect(named('Check method for Jenkins')).toBeTruthy();
  await next();
  await next();
  await choose(document.getElementById('monitor-trigger') ?? undefined, 'file');
  expect(document.getElementById('monitor-file')).toBeTruthy();
  await choose(document.getElementById('monitor-trigger') ?? undefined, 'cron');
  await next();
  const { next: _next, last: _last, weeklyCost: _cost, ...rule } = start;
  expect(sent('automations edit')).toEqual(rule);
  expect(asked('bots create')).toHaveLength(0);
});

test('Home ends with its automations, and the header names the run that comes next', async () => {
  const tomorrow = new Date();
  tomorrow.setDate(tomorrow.getDate() + 1);
  const at = (hour: number) => new Date(tomorrow.setHours(hour, 0, 0, 0)).toISOString();
  const rule = {
    ...NO_RUNS,
    name: 'Morning digest',
    project: 'lantern-cove',
    enabled: true,
    when: 'cron' as const,
    cron: '0 9 * * *',
    run: 'ask' as const,
    bot: 'scout',
    prompt: 'What changed?',
    guardrail: 'allow' as const,
    next: at(9),
  };
  // Without a goal its Heartbeat wakes nothing, though it comes sooner.
  const heartbeat = { ...rule, name: 'scout-heartbeat', preset: 'heartbeat' as const, next: at(8) };
  const off = { ...rule, name: 'Tide report', enabled: false, next: null };
  const { byTestId } = await show({
    detail: { rules: [rule, heartbeat, off] },
    sessions: [
      {
        ...home,
        lastState: {
          state: 'idle',
          confidence: 1,
          at: '2026-12-15T09:00:00.000Z',
          source: 'hook',
        },
      },
    ],
  });
  expect(byTestId('bot-counts')[0]?.textContent).toMatch(
    /^Idle, next tomorrow .*9.*, Morning digest$/,
  );
  const groups = [...(panel()?.querySelectorAll<HTMLElement>('[data-group]') ?? [])];
  expect(groups.at(-1)?.dataset.group).toBe('Automations');
  expect(
    [...(group('Automations')?.querySelectorAll('li') ?? [])].map((line) => line.textContent),
  ).toEqual(['Morning digestEvery day at 9:00 AM', 'Tide reportOff']);
  await click(button('Morning digest', group('Automations') ?? undefined));
  expect(document.querySelector('[data-testid="bot-settings"] h2')?.textContent).toBe('Schedule');
  await click(button('Back to Scout'));
  expect(group('Automations')).not.toBeNull();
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
