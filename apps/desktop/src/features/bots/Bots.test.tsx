// @vitest-environment happy-dom

import { beforeEach, expect, test } from 'vitest';
import {
  choose,
  click,
  fill,
  managedRow,
  NO_RUNS,
  PROJECTS,
  pick,
  press,
  testBot,
  testBotDetail,
} from '@/lib/testing';
import { envelope, failure } from '@/lib/testing/replies';
import { button, named, settled, show } from './botsFixture';

beforeEach(() => localStorage.clear());

const scout = testBot('scout', { project: 'lantern-cove', branch: 'bot/scout' });
const standup = testBot('daily-standup', { avatar: 'rabbit-pink' });
const home = managedRow('aaaaaaaa', { bot: 'scout', home: true, children: ['bbbbbbbb'] });
const worker = managedRow('bbbbbbbb', {
  bot: 'scout',
  parent: 'aaaaaaaa',
  parentNow: 'aaaaaaaa',
  goal: 'Fix the tide clock',
});

test('two bots, one with a worker: the one whose session is open is marked, a click opens its chat', async () => {
  const { byTestId, views, asked } = await show([scout, standup], [home, worker]);
  const rows = byTestId('sidebar-bot');
  expect(rows.map((row) => [row.dataset.bot, row.getAttribute('aria-current')])).toEqual([
    ['scout', 'page'],
    ['daily-standup', null],
  ]);
  expect(rows[1]?.textContent).toContain('Daily standup');
  await click(rows[0]);
  expect(asked('bots chat')).toEqual([]);
  await click(rows[1]);
  expect(asked('bots chat')).toEqual([['--json', 'bots', 'chat', '--', 'daily-standup']]);
  expect(views).toEqual([
    { kind: 'session', id: 'aaaaaaaa' },
    { kind: 'session', id: 'cccccccc' },
  ]);
});

test('a paused bot starts nothing when its row is opened: it offers Resume, or shows the chat it had', async () => {
  const paused = { ...standup, paused: { at: '2026-12-15T09:00:00.000Z', waiting: [] } };
  const answers = {
    'bots resume': () => envelope({ items: [{ name: paused.name, ok: true, result: {} }] }),
  };
  const never = await show([paused], [], answers);
  await click(never.byTestId('sidebar-bot')[0]);
  expect(never.asked('bots chat')).toEqual([]);
  expect(never.views).toEqual([]);
  expect(never.byTestId('toast')[0]?.textContent).toContain('Daily standup is paused');
  await click(never.byTestId('toast-link')[0]);
  expect(never.asked('bots resume')).toHaveLength(1);
  expect(never.views).toEqual([{ kind: 'session', id: 'cccccccc' }]);

  const ended = managedRow('dddddddd', {
    bot: paused.name,
    home: true,
    endedAt: '2026-12-15T08:00:00.000Z',
  });
  const once = await show([paused], [ended], answers);
  await click(once.byTestId('sidebar-bot')[0]);
  expect(once.asked('bots chat')).toEqual([]);
  expect(once.views).toEqual([{ kind: 'session', id: 'dddddddd' }]);
});

test('the open bot unfolds its chat and workers until it is folded, which is remembered', async () => {
  const thread = managedRow('ffffffff', {
    bot: 'scout',
    name: 'Slack: Wren (U0WREN)',
    slack: { channel: 'C0HARBOUR', thread: '1.1' },
  });
  const open = () => show([scout, standup], [home, worker, thread]);
  let { byTestId, views } = await open();
  expect(byTestId('bot-thread').map((row) => row.title)).toEqual([
    'Home chat',
    'Fix the tide clock',
    'Slack: Wren (U0WREN)',
  ]);
  expect(byTestId('bot-thread')[1]?.getAttribute('aria-current')).toBe('page');
  await click(byTestId('bot-thread')[1]);
  await click(byTestId('bot-thread')[2]);
  expect(views).toEqual([
    { kind: 'session', id: 'bbbbbbbb' },
    { kind: 'session', id: 'ffffffff' },
  ]);
  await click(named('Fold Scout'));
  expect(byTestId('bot-thread')).toHaveLength(0);
  ({ byTestId, views } = await open());
  expect(byTestId('bot-thread')).toHaveLength(0);
  await click(named('Unfold Scout'));
  expect(byTestId('bot-thread')).toHaveLength(3);
});

test("a bot's worker and Slack thread have an X that asks to archive or delete them, its chat none", async () => {
  const thread = managedRow('ffffffff', {
    bot: 'scout',
    name: 'Slack: Wren',
    slack: { channel: 'C0HARBOUR', thread: '1.1' },
  });
  const { archived, views } = await show([scout], [home, worker, thread]);
  expect(document.querySelectorAll('[aria-label^="Archive or delete"]')).toHaveLength(2);
  await click(named('Archive or delete Fix the tide clock (bbbbbbbb)'));
  await click(named('Archive or delete Slack: Wren (ffffffff)'));
  expect(archived).toEqual(['bbbbbbbb', 'ffffffff']);
  expect(views).toEqual([]);
});

test('a separate chat shows under its bot with an X that closes it, and the menu starts another', async () => {
  const chat = managedRow('eeeeeeee', { bot: 'scout', botChat: true, name: 'Tide sources' });
  const { asked, byTestId, views } = await show([scout], [home, chat], {
    'bots chats close': () => envelope({ session: 'eeeeeeee' }),
  });
  await click(named('Unfold Scout'));
  await click(byTestId('bot-thread').find((each) => each.textContent?.includes('Tide sources')));
  expect(views).toEqual([{ kind: 'session', id: 'eeeeeeee' }]);
  await click(named('Close Tide sources (eeeeeeee)'));
  expect(asked('bots chats close')).toHaveLength(1);
  await press(named('More actions for Scout'), 'Enter');
  await click(button('New chat'));
  expect(byTestId('new-chat-dialog')).toHaveLength(1);
});

test("a bot's arrow shows its sessions without opening it", async () => {
  const { byTestId, views, asked } = await show([scout], [home, worker], {}, 'eeeeeeee');
  expect(byTestId('bot-thread')).toHaveLength(0);
  await click(named('Unfold Scout'));
  expect(byTestId('bot-thread')).toHaveLength(2);
  expect([views, asked('bots chat')]).toEqual([[], []]);
  await click(named('Fold Scout'));
  expect(byTestId('bot-thread')).toHaveLength(0);
});

test('a folded bot with an unread worker has a dot on its avatar, which moves to the worker once unfolded', async () => {
  const { byTestId } = await show(
    [scout, standup],
    [home, { ...worker, unread: true }],
    {},
    'elsewhere',
  );
  const dots = () =>
    byTestId('bot-unread').map((dot) =>
      dot.closest('[data-testid="bot-avatar"]')
        ? dot.closest<HTMLElement>('[data-bot]')?.dataset.bot
        : dot.closest<HTMLElement>('[data-testid="bot-thread"]')?.title,
    );
  expect(dots()).toEqual(['scout']);
  await click(named('Unfold Scout'));
  expect(dots()).toEqual(['Fix the tide clock']);
});

test('folded, the Bots group says that a bot needs the person', async () => {
  const waits = { ...standup, needsYou: { count: 2, sessions: [] } };
  const { byTestId } = await show([scout, waits]);
  expect(byTestId('bot-line')[1]?.textContent).toBe('2 need you');
  await click(named('Fold Bots') ?? button('Bots'));
  expect(byTestId('bots-need-you')[0]?.textContent).toBe('1 needs you');
});

test('with no bots and no scheduler, installing it is the first step, and it goes away once done', async () => {
  let loaded = false;
  const status = () => envelope({ installed: loaded, loaded, runs: [] });
  let fails = true;
  const { byTestId, asked } = await show([], [], {
    'automations status': status,
    'automations install': () => {
      if (fails) return failure('launchctl refused');
      loaded = true;
      return status();
    },
  });
  const step = () => byTestId('scheduler-step')[0]?.textContent;
  expect(step()).toContain('Chat works without it.');
  expect(asked('automations install')).toHaveLength(0);
  await click(button('Install scheduler'));
  expect(step()).toContain('could not be installed: launchctl refused');
  fails = false;
  await click(button('Try again'));
  expect(step()).toBeUndefined();
});

test('the reminder to install the scheduler can be closed, and stays closed', async () => {
  const missing = {
    'automations status': () => envelope({ installed: false, loaded: false, runs: [] }),
  };
  const first = await show([], [], missing);
  await click(named('Close scheduler reminder'));
  expect(first.byTestId('scheduler-step')).toHaveLength(0);
  const again = await show([], [], missing);
  expect(again.byTestId('scheduler-step')).toHaveLength(0);
  localStorage.removeItem('mesa.schedulerReminder');
  // Before there is a profile, its setup comes first.
  const config = () => failure('no profile', 'not_found');
  const none = await show([], [], { ...missing, config });
  expect(none.byTestId('scheduler-step')).toHaveLength(0);
});

test('bots are found by name, by their work and by what they are doing', async () => {
  const { byTestId } = await show(
    [{ ...scout, items: ['Round the tide heights'] }, standup],
    [home, worker],
  );
  const shown = () => byTestId('sidebar-bot').map((row) => row.dataset.bot);
  await click(named('Search bots'));
  await fill(named('Bot or work item') as HTMLInputElement, 'daily st');
  expect(shown()).toEqual(['daily-standup']);
  await fill(named('Bot or work item') as HTMLInputElement, 'tide heights');
  expect(shown()).toEqual(['scout']);
  await press(named('Bot or work item'), 'Escape');
  expect(shown()).toEqual(['scout', 'daily-standup']);
  await press(named('Filter bots'), 'Enter');
  await click(button('Working'));
  expect(shown()).toEqual(['scout']);
  await press(named('Filter bots'), 'Enter');
  await click(button('Working'));
  await press(named('Filter bots'), 'Enter');
  await click(button('Paused'));
  expect(byTestId('sidebar-group')[0]?.textContent).toContain('No bot matches');
});

test('folded, the group shows four avatars and the rest as a number, and stays folded', async () => {
  const five = ['ebb', 'flow', 'gull', 'kelp', 'reef'].map((name) => testBot(name));
  let { byTestId } = await show(five);
  await click(button('Bots'));
  expect(byTestId('sidebar-bot')).toHaveLength(0);
  expect(byTestId('bot-avatar')).toHaveLength(4);
  expect(byTestId('sidebar-group')[0]?.textContent).toContain('+1');
  ({ byTestId } = await show(five));
  expect(byTestId('sidebar-bot')).toHaveLength(0);
  await click(button('Bots+1') ?? button('Bots'));
  expect(byTestId('sidebar-bot')).toHaveLength(5);
});

test('folded, the group has a dot by the number when a bot it hides is unread', async () => {
  const five = ['ebb', 'flow', 'gull', 'kelp', 'reef'].map((name) => testBot(name));
  const unread = managedRow('aaaaaaaa', { bot: 'reef', home: true, unread: true });
  const { byTestId } = await show(five, [unread], {}, 'elsewhere');
  await click(button('Bots'));
  expect(byTestId('bot-unread')).toHaveLength(1);
  expect(byTestId('bot-unread')[0]?.parentElement?.textContent).toBe('+1');
});

test('bots that cannot be read leave their sessions under Projects', async () => {
  const listed = async (answers = {}) =>
    (await show([scout], [home, worker], answers)).byTestId('in-projects')[0]?.textContent;
  expect(await listed()).toBe('0');
  expect(
    await listed({ 'bots list': () => failure('bots.yaml does not parse', 'invalid_config') }),
  ).toBe('2');
});

test('Edit bot shows the saved connector and schedule and opens its monitor without losing a draft', async () => {
  const rule = {
    ...NO_RUNS,
    name: 'Nightly tests',
    bot: scout.name,
    project: 'lantern-cove',
    enabled: false,
    when: 'cron' as const,
    cron: '0 9 * * *',
    run: 'ask' as const,
    prompt: 'Check failures',
    guardrail: 'allow' as const,
    monitor: {
      source: 'Bitrise',
      scope: 'harbor/ios',
      server: 'builds',
      response: 'investigate' as const,
    },
  };
  const { byTestId, asked } = await show([scout], [home], {
    'bots show': () => envelope(testBotDetail(scout, { rules: [rule] })),
    'bots reports': () => envelope([]),
    projects: () => envelope(PROJECTS),
    'automations edit': () => envelope(rule),
    'bots set': () => envelope({ changes: [], widens: [] }),
  });
  await press(named('More actions for Scout'), 'Enter');
  await click(button('Edit bot'));
  const dialog = byTestId('edit-bot-dialog')[0];
  expect(button('Edit schedule')).toBeDefined();
  expect(button('Goals (0)')).toBeDefined();
  expect(button('Who can ask')).toBeDefined();
  expect(dialog?.textContent).toContain('Bitrise · builds · harbor/ios');
  expect(dialog?.textContent).toContain('Every day at 09:00');
  await click(dialog?.querySelector<HTMLElement>('button[title="Nightly tests"]') ?? undefined);
  expect(button('Run now')?.getAttribute('type')).toBe('button');
  await fill('bot-purpose', 'Keep my draft');
  await click(button('Goals (0)'));
  expect(byTestId('bot-work')[0]?.textContent).toContain('No goal yet');
  await click(byTestId('close-bot-work')[0]);
  await click(button('Edit monitor'));
  expect((document.getElementById('monitor-server') as HTMLSelectElement).value).toBe('builds');
  expect(named('Check method for Bitrise')).toBeTruthy();
  await fill('monitor-scope', 'harbor/android');
  await click(byTestId('monitor-submit')[0]);
  await click(byTestId('monitor-submit')[0]);
  await click(byTestId('monitor-submit')[0]);
  const saved = asked('automations edit')[0]?.find((arg) => arg.startsWith('{'));
  expect(JSON.parse(saved ?? '{}')).toMatchObject({
    enabled: false,
    cron: rule.cron,
    monitor: { ...rule.monitor, scope: 'harbor/android' },
  });
  expect((document.getElementById('bot-purpose') as HTMLTextAreaElement).value).toBe(
    'Keep my draft',
  );
  expect(asked('bots set').every((args) => args.includes('--check'))).toBe(true);
});

test('Edit bot saves what changed once, marks what waits, and asks for a yes before it widens', async () => {
  const { byTestId, asked } = await show([scout], [home], {
    'bots set': (args) => {
      const widens = args.includes('trust') ? ['permissionMode'] : [];
      const changes = [
        { key: 'model', applies: 'next-session' },
        ...(args.includes('trust') ? [{ key: 'permissionMode', applies: 'now' }] : []),
      ];
      return args.includes('--check')
        ? envelope({ changes, widens })
        : envelope({ ...scout, changes, receipt: null });
    },
  });
  await press(named('More actions for Scout'), 'Enter');
  await click(button('Edit bot'));
  const save = () => byTestId('edit-bot-save')[0] as HTMLButtonElement;
  expect((document.getElementById('bot-purpose') as HTMLTextAreaElement).value).toBe(
    'Keeps CI on main green.',
  );
  expect(save().disabled).toBe(true);
  await pick(document.getElementById('bot-model'), 'Sonnet 9.1');
  await settled();
  expect(
    byTestId('edit-bot-dialog')[0]?.textContent?.match(/Waits for its next session/g),
  ).toHaveLength(1);
  expect(save().disabled).toBe(false);
  await click(button('Trust'));
  expect(save().disabled).toBe(true);
  await settled();
  expect(byTestId('bot-widens')[0]?.textContent).toContain(
    'Scout and its workers will stop asking you',
  );
  expect(save().disabled).toBe(true);
  await click(
    byTestId('bot-widens')[0]?.querySelector<HTMLElement>('[role="checkbox"]') ?? undefined,
  );
  await click(save());
  expect(asked('bots set --widen')).toEqual([
    [
      '--json',
      'bots',
      'set',
      '--widen',
      '--',
      'scout',
      'model',
      'sonnet',
      'permissionMode',
      'trust',
    ],
  ]);
  expect(asked('bots set --').filter((args) => !args.includes('--check'))).toHaveLength(1);
  expect(byTestId('edit-bot-dialog')).toHaveLength(0);
});

test('Read only says that the bot answers without a yes', async () => {
  const { byTestId } = await show([scout], [home], {
    'bots set': () =>
      envelope({
        changes: [{ key: 'permissionMode', applies: 'next-session' }],
        widens: ['permissionMode'],
      }),
  });
  await press(named('More actions for Scout'), 'Enter');
  await click(button('Edit bot'));
  await click(button('Read only'));
  await settled();
  expect(byTestId('bot-widens')[0]?.textContent).toContain('Scout will answer without asking you');
});

test('a change the CLI refuses says why and cannot be saved', async () => {
  const { byTestId } = await show([scout], [], {
    'bots set': () => failure('there is a bot named tide already'),
  });
  await press(named('More actions for Scout'), 'Enter');
  await click(button('Edit bot'));
  await fill('bot-name', 'Tide');
  await settled();
  expect(byTestId('edit-bot-dialog')[0]?.textContent).toContain(
    'there is a bot named tide already',
  );
  expect((byTestId('edit-bot-save')[0] as HTMLButtonElement).disabled).toBe(true);
});

test('Edit bot picks an advisor and what it checks, once a bot is one', async () => {
  const advisor = testBot('harbour-advisor', { advisorLines: 400 });
  const { asked, byTestId } = await show([scout, advisor], [], {
    'bots set': () =>
      envelope({ ...scout, changes: [{ key: 'advisor', applies: 'next-session' }], widens: [] }),
  });
  await press(named('More actions for Scout'), 'Enter');
  await click(button('Edit bot'));
  expect(byTestId('advisor-checks')).toHaveLength(0);
  await choose(document.getElementById('bot-advisor') ?? undefined, 'harbour-advisor');
  await choose(byTestId('advisor-checks')[0], 'plan');
  await settled();
  await click(byTestId('edit-bot-save')[0]);
  expect(asked('bots set').at(-1)).toEqual([
    ...['--json', 'bots', 'set', '--', 'scout', 'advisor', 'harbour-advisor'],
    ...['advisorChecks', 'plan'],
  ]);
});

test('Edit bot reuses the mode choices for a session advisor', async () => {
  const sage = testBot('sage', { advisorMode: 'questions' });
  const { asked, byTestId } = await show([sage], [], {
    'bots set': () =>
      envelope({ ...sage, changes: [{ key: 'advisorMode', applies: 'next-session' }], widens: [] }),
  });
  await press(named('More actions for Sage'), 'Enter');
  await click(button('Edit bot'));
  await click(button('Plan review'));
  await settled();
  await click(byTestId('edit-bot-save')[0]);
  expect(asked('bots set').at(-1)).toEqual([
    '--json',
    'bots',
    'set',
    '--',
    'sage',
    'advisorMode',
    'plans',
  ]);
});

test('Edit bot of an advisor sets what it advises, and warns before all projects', async () => {
  const sage = testBot('sage', { advisorLines: 400, project: 'lantern-cove', advises: ['this'] });
  const { asked, byTestId } = await show([scout, sage], [], {
    'bots set': () =>
      envelope({ ...sage, changes: [{ key: 'advises', applies: 'now' }], widens: [] }),
  });
  await press(named('More actions for Sage'), 'Enter');
  await click(button('Edit bot'));
  const field = document.getElementById('bot-advises') as HTMLSelectElement;
  expect(field.value).toBe('this');
  expect(document.body.textContent).not.toContain('This includes projects you add later.');
  await choose(field, 'all');
  expect(document.body.textContent).toContain(
    'Claude Code waits for approval before editing files.',
  );
  await settled();
  await click(byTestId('edit-bot-save')[0]);
  expect(asked('bots set').at(-1)).toEqual([
    '--json',
    'bots',
    'set',
    '--',
    'sage',
    'advises',
    'all',
  ]);
});

test('Remove says what stops and what stays, and asks first', async () => {
  const { byTestId, asked } = await show([scout], [home, worker], {
    'bots remove': () => envelope({ note: 'bots/scout.md' }),
  });
  await press(named('More actions for Scout'), 'Enter');
  await click(button('Remove'));
  expect(asked('bots remove')).toEqual([]);
  const text = byTestId('remove-bot-dialog')[0]?.textContent;
  expect(text).toContain('Its chat and 1 worker stop now.');
  expect(text).toContain('Its memory note stays in your vault, and its branch bot/scout stays');
  await click(byTestId('remove-bot')[0]);
  expect(asked('bots remove')).toEqual([['--json', 'bots', 'remove', '--stop', '--', 'scout']]);
});

test('several are paused at once from the group menu, each with its own result', async () => {
  const { byTestId, asked } = await show([scout, standup], [], {
    'bots pause': () =>
      envelope({
        items: [
          { name: 'scout', ok: true, result: {} },
          { name: 'daily-standup', ok: false, error: { code: 'usage', message: 'it is busy' } },
        ],
      }),
  });
  await click(named('Bots menu'));
  await click(button('Pause or resume several'));
  const dialog = byTestId('pause-several-dialog')[0];
  for (const box of dialog?.querySelectorAll<HTMLElement>('[role="checkbox"]') ?? [])
    await click(box);
  await click(byTestId('pause-several')[0]);
  expect(asked('bots pause')).toEqual([
    ['--json', 'bots', 'pause', '--', 'scout', 'daily-standup'],
  ]);
  expect(
    [...(dialog?.querySelectorAll('[role="status"]') ?? [])].map((s) => s.textContent),
  ).toEqual(['Paused', 'Not paused: it is busy']);
});
