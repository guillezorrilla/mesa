// @vitest-environment happy-dom

import type { BotSuggestions, BotTemplate } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { choose, click, fill, PROJECTS, pick, testBot } from '@/lib/testing';
import { envelope, failure } from '@/lib/testing/replies';
import { button, named, settled, show } from '../botsFixture';

beforeEach(() => localStorage.clear());

const github = { need: 'forge', label: 'GitHub', ready: true } as const;
const template = (id: string, extra: Partial<BotTemplate> = {}): BotTemplate => ({
  id,
  group: 'Releases',
  name: 'CI failures',
  pitch: 'Says why a check failed.',
  purpose: 'Watch the checks.',
  does: ['Reads each failed check'],
  goals: [{ text: 'Main stays green' }],
  rules: [
    {
      name: 'failed-check',
      says: 'When a check fails',
      note: 'Explains it',
      when: 'pr',
      checkIn: false,
    },
    {
      name: 'weekly',
      says: 'Mondays at 9:00 AM',
      note: 'Lists the flakes',
      when: 'cron',
      checkIn: true,
    },
  ],
  needs: [github],
  skills: [],
  permissionMode: 'trust',
  avatar: 'owl-green',
  source: 'shipped',
  available: true,
  ...extra,
});
const TEMPLATES = [
  template('pr-review', { group: 'Code', name: 'Pull request review', avatar: 'fox-purple' }),
  template('ci-failures'),
  template('ticket-triage', {
    group: 'Planning',
    name: 'Ticket triage',
    needs: [
      {
        need: 'tracker',
        label: 'Tracker',
        ready: false,
        why: 'lantern-cove follows no ticket view',
        fix: 'follow a ticket view with mesa tickets follow',
      },
    ],
    available: false,
  }),
];
const suggestion = {
  id: 'b1',
  since: '2026-11-20T10:00:00.000Z',
  project: 'harbour-lights',
  sessions: [
    'Rewrite the tide fixture',
    'Update the mooring fixtures',
    'Fix a fixture',
    'Fixtures',
  ].map((title, n) => ({ id: `tide000${n}`, title })),
  template: template('fixture-keeper', {
    name: 'Fixture keeper',
    goals: [{ text: 'No stale fixture' }],
    rules: [
      {
        name: 'ask',
        says: 'Wednesdays at 9:00 AM',
        note: 'Checks them',
        when: 'cron',
        checkIn: false,
      },
    ],
    needs: [],
    avatar: 'bear-yellow',
    source: 'sessions',
  }),
};
const looked = (extra: Partial<BotSuggestions> = {}): BotSuggestions => ({
  sessions: 64,
  days: 30,
  enough: true,
  estimatedCostUsd: 0.04,
  suggestions: [],
  ...extra,
});

/** New bot open on a profile with the bots `names`. */
async function opened(answers: Parameters<typeof show>[2] = {}, names: string[] = ['scout']) {
  const shown = await show(
    names.map((name) => testBot(name)),
    [],
    {
      'bots templates': () => envelope({ templates: TEMPLATES, broken: [] }),
      'tickets views': () => envelope([]),
      'bots suggest': () => envelope(looked()),
      'bots create': (args) => envelope({ ...testBot(args.at(-1) ?? ''), receipt: null }),
      ...answers,
    },
  );
  await click(named('New bot'));
  await settled();
  const start = async (id: string) => {
    for (const folded of document.querySelectorAll('[data-group] [aria-expanded="false"]'))
      await click(folded as HTMLElement);
    await click(shown.byTestId('new-bot-start').find((each) => each.dataset.start === id));
  };
  const create = () => shown.byTestId('new-bot-create')[0] as HTMLButtonElement;
  const dialog = () => shown.byTestId('new-bot-dialog')[0];
  return { ...shown, start, create, dialog };
}
const value = (id: string) => (document.getElementById(id) as HTMLInputElement).value;

test('it opens from scratch, and a template found by a word fills the bot in, its check-in off', async () => {
  const { byTestId, asked } = await opened();
  expect([value('new-bot-name'), value('new-bot-goal')]).toEqual(['', '']);
  await fill(named('Search templates') as HTMLInputElement, 'no such thing');
  expect(document.body.textContent).toContain('No template matches');
  await fill(named('Search templates') as HTMLInputElement, 'ci fail');
  expect(byTestId('new-bot-start')).toHaveLength(3);
  await click(byTestId('new-bot-start')[2]);
  await fill(named('Search templates') as HTMLInputElement, '');
  const groups = [...document.querySelectorAll<HTMLElement>('[data-group]')];
  expect(groups.map(({ dataset }) => dataset.group)).toEqual(['Code', 'Releases', 'Planning']);
  expect(
    byTestId('new-bot-start').map((each) => [each.textContent, each.getAttribute('aria-current')]),
  ).toEqual([
    ['From scratch', null],
    ['From my sessions', null],
    ['CI failures', 'true'],
  ]);
  expect([value('new-bot-name'), value('new-bot-goal')]).toEqual([
    'CI failures',
    'Main stays green',
  ]);
  expect(byTestId('bot-rule').map((each) => each.textContent)).toEqual([
    'When a check failsExplains it',
    'Mondays at 9:00 AMLists the flakes',
  ]);
  const switches = [...document.querySelectorAll('[role="switch"]')];
  expect(switches.map((each) => each.getAttribute('aria-checked'))).toEqual(['true', 'false']);
  expect(byTestId('bot-need')[0]?.textContent).toBe('GitHubConnected');
  // Opening it reads, and starts or makes nothing.
  expect(asked('bots suggest')).toEqual([['--json', 'bots', 'suggest', '--dry-run']]);
  expect(asked('bots create')).toEqual([]);
});

test('a template that only reads says when its agent would stop and ask', async () => {
  const reads = template('ci-failures', { permissionMode: 'read' });
  const why = 'it needs Antigravity CLI 1.6.7 or later';
  const { dialog, start } = await opened({
    'bots templates': () => envelope({ templates: [reads], broken: [] }),
    agents: () => envelope({ claude: { bots: { read: { chatOnly: false, why } } } }),
  });
  await start('ci-failures');
  expect(dialog()?.textContent).toContain('Its runs may stop and wait for you');
  expect(dialog()?.textContent).toContain(why);
});

test('a template of no project starts in General, says what it reads, and waits to be turned on', async () => {
  const brief = template('personal-assistant', {
    group: 'Personal',
    name: 'Personal assistant',
    rules: [
      {
        name: 'morning-brief',
        says: 'Weekdays at 7:30 AM',
        note: 'Writes your brief',
        when: 'cron',
        schedule: '30 7 * * 1-5',
        checkIn: false,
        optional: true,
      },
    ],
    needs: [],
    general: true,
    connectors: ['Calendar', 'Mail'],
  });
  const { start, byTestId, create, asked } = await opened({
    'bots templates': () => envelope({ templates: [...TEMPLATES, brief], broken: [] }),
  });
  // A change to the template it opened on keeps that one's project, and no other's.
  await fill('new-bot-name', 'Checks');
  await start('personal-assistant');
  expect(byTestId('bot-connectors')[0]?.textContent).toContain('Calendar, Mail');
  expect(document.querySelector('[role="switch"]')?.getAttribute('aria-checked')).toBe('false');
  await click(create());
  expect(asked('bots create')[0]).toContain('--project=');
});

test('the sidebar has the local catalog while a project connection is still being checked', async () => {
  const { start, create } = await opened({
    'bots templates': (args) =>
      args.some((arg) => arg.startsWith('--project='))
        ? new Promise<never>(() => {})
        : envelope({ templates: TEMPLATES, broken: [] }),
  });
  const groups = [...document.querySelectorAll<HTMLElement>('[data-group]')];
  expect(groups.map(({ dataset }) => dataset.group)).toContain('Releases');
  await start('ci-failures');
  expect(create().disabled).toBe(true);
});

test('a monitoring starter checks the chosen sources together on its default schedule', async () => {
  const triage = template('incident-triage', {
    group: 'Monitoring',
    name: 'Incident Triage',
    needs: [],
    rules: [
      {
        name: 'sentry',
        note: 'Check errors',
        says: 'Every 15 minutes',
        checkIn: false,
        when: 'cron',
        monitor: { source: 'Sentry', response: 'investigate' },
      },
    ],
  });
  const { start, create, asked } = await opened({
    'bots templates': () => envelope({ templates: [triage], broken: [] }),
  });
  await start(triage.id);
  await pick(document.getElementById('monitor-source'), 'Datadog');
  await fill('monitor-scope', 'env:prod');
  await pick(document.getElementById('monitor-add'), 'Slack');
  await fill('monitor-channel-1', '#ops');
  await click(create());
  const args = asked('bots create')[0];
  expect(args).toContain('--enable=sentry');
  const sources = args?.find((arg) => arg.startsWith('--sources='));
  expect(JSON.parse(sources?.slice('--sources='.length) ?? 'null')).toEqual([
    { source: 'Datadog', scope: 'env:prod' },
    { source: 'Slack', channel: '#ops' },
  ]);
});

test('a rule that is on with no scheduler installs it on Create, and a failed install makes no bot', async () => {
  let fails = true;
  const { byTestId, asked, start } = await opened(
    {
      'automations status': () => envelope({ installed: false, loaded: false, runs: [] }),
      'automations install': () =>
        fails ? failure('launchctl refused') : envelope({ installed: true }),
    },
    ['ci-failures'],
  );
  await start('ci-failures');
  const create = () => byTestId('new-bot-create')[0];
  const rule = () =>
    byTestId('bot-rule')[0]?.querySelector<HTMLElement>('[role="switch"]') ?? undefined;
  expect(create()?.textContent).toBe('Install scheduler and create');
  await click(rule());
  expect(create()?.textContent).toBe('Create bot');
  await click(rule());
  await click(create());
  expect(byTestId('new-bot-dialog')[0]?.textContent).toContain('launchctl refused');
  expect(asked('bots create')).toHaveLength(0);
  fails = false;
  await click(create());
  expect(asked('bots create')).toHaveLength(1);
});

test('Create makes the bot with only the rules switched on, and opens its chat', async () => {
  const { byTestId, asked, views, create, start } = await opened({}, ['ci-failures']);
  await start('ci-failures');
  expect(value('new-bot-name')).toBe('CI failures 2');
  await fill('new-bot-goal', 'No red check waits');
  await click(create());
  expect(asked('bots create')).toEqual([
    [
      '--json',
      'bots',
      'create',
      '--template=ci-failures',
      '--goal=No red check waits',
      '--avatar=owl-green',
      '--project=lantern-cove',
      '--enable=failed-check',
      '--',
      'ci-failures-2',
    ],
  ]);
  expect(byTestId('new-bot-dialog')).toHaveLength(0);
  expect(views).toEqual([{ kind: 'session', id: 'cccccccc' }]);
});

test('a template with a missing need says which, links to the fix, and can be made to connect later', async () => {
  const { byTestId, start, create, asked } = await opened();
  await start('ticket-triage');
  expect(byTestId('new-bot-missing')[0]?.textContent).toContain(
    'starts watching once you connect a tracker',
  );
  await click(create());
  expect(asked('bots create')[0]).toEqual(
    expect.arrayContaining(['--template=ticket-triage', '--connect-later']),
  );
});

test('timed work stays off while what it reads is not connected', async () => {
  const timed = template('docs-upkeep', {
    rules: [{ name: 'merged', says: 'Weekdays', note: 'Reads them', when: 'cron', checkIn: false }],
    needs: [{ ...github, ready: false }],
    available: false,
  });
  const { byTestId, start, create, asked } = await opened({
    'bots templates': () => envelope({ templates: [timed], broken: [] }),
  });
  await start('docs-upkeep');
  expect(byTestId('new-bot-missing')[0]?.textContent).toContain(
    'Turn on scheduled work after connecting',
  );
  await click(create());
  expect(asked('bots create')[0]).toContain('--connect-later');
  expect(asked('bots create')[0]?.join()).not.toContain('--enable');
});

test('the chief of staff sees the other bots, and wakes each morning, only when the person says so', async () => {
  const morning = { name: 'morning', says: 'Weekdays', note: 'Sums up', schedule: '0 8 * * 1-5' };
  const chief = template('chief-of-staff', {
    rules: [{ ...morning, when: 'cron', checkIn: false, optional: true }],
    needs: [],
    overview: true,
  });
  const { start, create, asked, dialog } = await opened({
    'bots templates': () => envelope({ templates: [chief], broken: [] }),
  });
  await start('chief-of-staff');
  expect(dialog()?.textContent).toContain('what it costs a week');
  const on = [...(dialog()?.querySelectorAll('[role="switch"][aria-checked="true"]') ?? [])];
  expect(on).toHaveLength(0);
  await click(document.getElementById('new-bot-overview') as HTMLElement);
  await click(create());
  const [made] = asked('bots create');
  expect(made).toContain('--overview=true');
  expect(made?.join()).not.toContain('--enable');
});

test('the way to connect a missing need leaves New bot for it', async () => {
  const { byTestId, start, views, dialog } = await opened();
  await start('ticket-triage');
  expect(dialog()?.textContent).toContain('lantern-cove follows no ticket view');
  await click(button('Follow a ticket view'));
  expect(byTestId('new-bot-dialog')).toHaveLength(0);
  expect(views).toEqual([{ kind: 'tasks' }]);
});

test('a look at the sessions says what it reads and costs, then lists the bots it found to open and create', async () => {
  let answered = false;
  const { byTestId, start, asked, create, dialog } = await opened({
    'automations status': () => envelope({ installed: false, loaded: false, runs: [] }),
    'automations install': () => envelope({ installed: true }),
    'bots suggest': (args) => {
      if (args.includes('accept')) return envelope({ ...testBot('fixture-keeper'), receipt: null });
      if (!args.includes('--dry-run')) answered = true;
      return envelope(looked({ suggestions: answered ? [suggestion] : [] }));
    },
  });
  await start('sessions');
  expect(dialog()?.textContent).toContain('the goals of your last 64 sessions');
  expect(dialog()?.textContent).toContain('It does not read the chats.');
  expect(dialog()?.textContent).toContain('Costs about $0.04');
  // There is no bot yet: nothing of one to set up.
  expect(create()).toBeUndefined();
  expect(byTestId('scheduler-step')).toHaveLength(0);
  await click(byTestId('look-at-sessions')[0]);
  expect(byTestId('found-bot').map((each) => each.textContent)).toEqual([
    expect.stringMatching(
      /Fixture keeper.*harbour-lights.*4 sessions since.*Wednesdays at 9:00 AM/,
    ),
  ]);
  await click(byTestId('found-bot')[0]);
  expect(byTestId('new-bot-reason')[0]?.textContent).toContain(
    'You started 4 sessions like this since',
  );
  expect(byTestId('new-bot-reason')[0]?.textContent).toContain(
    'Rewrite the tide fixture, Update the mooring fixtures, and 2 more',
  );
  await click(create());
  expect(asked('bots suggest accept')).toEqual([
    [
      '--json',
      'bots',
      'suggest',
      'accept',
      '--name=fixture-keeper',
      '--goal=No stale fixture',
      '--avatar=bear-yellow',
      '--project=harbour-lights',
      '--enable=ask',
      '--',
      'b1',
    ],
  ]);
});

test('a suggestion another look replaces while it is open goes back to the list', async () => {
  let answer = () => {};
  const { byTestId, start } = await opened({
    'bots suggest': (args) =>
      args.includes('--dry-run')
        ? envelope(looked({ suggestions: [suggestion] }))
        : new Promise((resolve) => {
            answer = () =>
              resolve(envelope(looked({ suggestions: [{ ...suggestion, id: 'b2' }] })));
          }),
  });
  await start('sessions');
  await click(byTestId('look-at-sessions')[0]);
  await click(byTestId('found-bot')[0]);
  expect(byTestId('new-bot-reason')).toHaveLength(1);
  answer();
  await settled();
  expect(byTestId('found-bot')).toHaveLength(1);
});

test('a dismissed suggestion leaves the list', async () => {
  let dismissed = false;
  const { byTestId, start } = await opened({
    'bots suggest': (args) => {
      if (args.includes('dismiss')) dismissed = true;
      return envelope(looked({ suggestions: dismissed ? [] : [suggestion] }));
    },
  });
  await start('b1');
  await click(button('Dismiss'));
  expect(byTestId('new-bot-start').map((each) => each.dataset.start)).not.toContain('b1');
  expect(byTestId('look-at-sessions')).toHaveLength(1);
});

test('too little history says why and keeps the templates; a run that fails can be tried again', async () => {
  const message = 'Not enough history yet: 4 of the 10 sessions it takes, in the last 30 days';
  const thin = await opened({
    'bots suggest': () => envelope(looked({ sessions: 4, enough: false, message })),
  });
  await thin.start('sessions');
  expect(thin.byTestId('thin-history')[0]?.textContent).toContain(message);
  expect(thin.byTestId('look-at-sessions')).toHaveLength(0);
  expect(thin.byTestId('new-bot-start')).toHaveLength(5);
  const failing = await opened({
    'bots suggest': (args) =>
      args.includes('--dry-run') ? envelope(looked()) : failure('the run failed'),
  });
  await failing.start('sessions');
  await click(failing.byTestId('look-at-sessions')[0]);
  expect((failing.byTestId('look-at-sessions')[0] as HTMLButtonElement).disabled).toBe(false);
});

test('with no bots the group shows two to start from, each opening New bot on it', async () => {
  const { byTestId, asked } = await show([], [], {
    'bots templates': () => envelope({ templates: TEMPLATES, broken: [] }),
    'bots suggest': () => envelope(looked()),
  });
  expect(byTestId('starter-bot').map((each) => each.textContent)).toEqual([
    'CI failures',
    'Pull request review',
  ]);
  await click(named('New bot: Pull request review'));
  await settled();
  expect(value('new-bot-name')).toBe('Pull request review');
  await click(button('Cancel'));
  await click(button('All templates'));
  await settled();
  expect(value('new-bot-name')).toBe('');
  expect(asked('bots create')).toEqual([]);
});

test('a goal alone makes a bot, named from it with one avatar throughout, and opens its chat', async () => {
  const { byTestId, views, asked } = await show([testBot('keeps-ci-main')], [], {
    'bots create': (args) => envelope({ ...testBot(args.at(-1) ?? ''), receipt: null }),
  });
  await click(named('New bot'));
  await click(byTestId('new-bot-start')[0]);
  const create = () => byTestId('new-bot-create')[0] as HTMLButtonElement;
  expect(create().disabled).toBe(true);
  await fill('new-bot-goal', 'Keeps CI on main green');
  await settled();
  expect(document.getElementById('new-bot-name-note')?.textContent).toBe('Named keeps-ci-main-2');
  expect(byTestId('new-bot-dialog')[0]?.querySelector('[data-avatar="owl-teal"]')).not.toBeNull();
  await fill('new-bot-name', 'Keeps CI main');
  expect(create().disabled).toBe(true);
  await fill('new-bot-name', '');
  // Typing a name or a goal never draws another animal.
  expect(asked('bots avatars')).toHaveLength(1);
  await pick(named('Agent: Claude Code Opus 9.1 (default)'), 'Sonnet 9.1');
  await click(create());
  expect(asked('bots create')).toEqual([
    [
      '--json',
      'bots',
      'create',
      '--goal=Keeps CI on main green',
      '--avatar=owl-teal',
      '--project=lantern-cove',
      '--agent=claude',
      '--model=sonnet',
      '--',
      'keeps-ci-main-2',
    ],
  ]);
  expect(byTestId('new-bot-dialog')).toHaveLength(0);
  expect(views).toEqual([{ kind: 'session', id: 'cccccccc' }]);
});

test('with no project in view a template starts on the first one, and From scratch on none', async () => {
  const answers = { 'bots templates': () => envelope({ templates: TEMPLATES, broken: [] }) };
  const { byTestId, asked } = await show([], [], answers, 'bbbbbbbb', '');
  await click(named('New bot: CI failures'));
  await settled();
  const project = () =>
    document.querySelector('button[aria-label^="Project: "]')?.getAttribute('aria-label');
  expect(project()).toBe(`Project: ${PROJECTS[0]?.name}`);
  expect(asked('bots templates --project').length).toBeGreaterThan(0);
  await click(byTestId('new-bot-start')[0]);
  expect(project()).toBe('Project: General');
});

test('an Advisor keeps its selected projects when its chat moves to General', async () => {
  const advisor = template('advisor', {
    group: 'Code',
    name: 'Advisor',
    advisorMode: 'questions',
    rules: [],
    needs: [],
  });
  const { start, create, asked, byTestId } = await opened({
    'bots templates': () => envelope({ templates: [...TEMPLATES, advisor], broken: [] }),
  });
  await start('ci-failures');
  expect(document.getElementById('new-bot-advises')).toBeNull();
  await start('advisor');
  expect(byTestId('choice-questions')[0]?.getAttribute('aria-checked')).toBe('true');
  expect(document.body.textContent).not.toContain('Comes with');
  await click(byTestId('choice-plans')[0]);
  expect(document.body.textContent).toContain('checks each plan before the work starts');
  await click(byTestId('choice-lead')[0]);
  const field = document.getElementById('new-bot-advises') as HTMLSelectElement;
  expect(field.value).toBe('this');
  await choose(field, 'chosen');
  const other = (PROJECTS[1] as { name: string }).name;
  await click(document.getElementById(`new-bot-advises-${other}`) ?? undefined);
  await pick(named('Chat: lantern-cove'), 'General');
  await settled();
  expect(document.body.textContent).toContain('2 selected');
  await click(create());
  expect(asked('bots create')[0]).toEqual(
    expect.arrayContaining([
      '--project=',
      '--advisor-mode=lead',
      `--advises=lantern-cove,${other}`,
    ]),
  );
  expect(asked('bots set')).toEqual([]);
  expect(asked('bots chat')).toHaveLength(1);
});

test('Ticket triage watches a saved view with daily checks on and ticket edits opt-in', async () => {
  const triage = template('ticket-triage', {
    name: 'Ticket triage',
    rules: [
      { name: 'new-ticket', when: 'ticket', says: 'New tickets', note: 'Sorts', checkIn: false },
      {
        name: 'related-changes',
        when: 'ticket',
        says: 'Every day at 9:00 AM',
        note: 'Related',
        checkIn: false,
        schedule: '0 9 * * *',
      },
    ],
    needs: [],
  });
  const { start, create, asked, byTestId } = await opened({
    'bots templates': () => envelope({ templates: [triage], broken: [] }),
    'tickets views': () =>
      envelope([
        {
          name: 'Summer sprint',
          provider: 'jira',
          describe: 'Active sprint',
          following: ['a', 'b'],
        },
      ]),
  });
  await start('ticket-triage');
  await settled();
  await pick(document.getElementById('new-bot-view'), 'Summer sprint');
  await settled();
  await pick(named('Chat: lantern-cove'), 'General');
  await settled();
  const daily = byTestId('bot-rule')[1]?.querySelector<HTMLElement>('[role="switch"]');
  expect(daily?.getAttribute('aria-checked')).toBe('true');
  expect(button('Suggest in chat')?.getAttribute('aria-checked')).toBe('true');
  await click(button('Update tickets'));
  await click(byTestId('change-schedule')[0]);
  await click(button('Weekly'));
  await fill(named('Run at') as HTMLInputElement, '11:30');
  await click(button('Apply schedule'));
  await click(create());
  expect(asked('bots create')[0]).toEqual(
    expect.arrayContaining([
      '--project=',
      '--view=Summer sprint',
      '--enable=new-ticket,related-changes',
      '--update-tickets',
      '--schedules={"related-changes":"30 11 * * 1"}',
    ]),
  );
});
