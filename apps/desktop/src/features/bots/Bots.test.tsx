// @vitest-environment happy-dom

import type { Bot, TreeRow } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import {
  choose,
  click,
  fakeBridge,
  fill,
  managedRow,
  PROJECTS,
  press,
  renderWithMesa,
  testBot,
} from '@/lib/testing';
import { envelope, failure } from '@/lib/testing/replies';
import type { WorkspaceView } from '@/lib/workspaceView';
import { BotDialogs } from './BotDialogs';
import { BotsGroup } from './sidebar/BotsGroup';
import { BotsContext, projectSessions, useBots } from './useBots';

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

/** The group and its dialogs over `bots`, with what was opened and what was asked of the CLI. */
async function show(
  bots: Bot[],
  sessions: TreeRow[] = [],
  answers: Parameters<typeof fakeBridge>[0] = {},
  shown = 'bbbbbbbb',
) {
  const views: WorkspaceView[] = [];
  const { bridge, calls } = fakeBridge({
    'bots list': () => envelope(bots),
    'bots avatars': () => envelope({ animals: [], colors: [], ids: [], pick: 'owl-teal' }),
    'bots show': (args) =>
      envelope({
        ...bots.find(({ name }) => name === args.at(-1)),
        purpose: 'Keeps CI on main green.',
        memory: [],
        note: 'bots/scout.md',
      }),
    'bots chat': () => envelope({ ...managedRow('cccccccc'), home: 'started', receipt: null }),
    ...answers,
  });
  function Screen() {
    const value = useBots({ sessions, navigateLatest: (view) => views.push(view) });
    return (
      <BotsContext value={value}>
        <BotsGroup view={{ kind: 'session', id: shown }} onView={(view) => views.push(view)} />
        <i data-testid="in-projects">{projectSessions(sessions, value.bots).length}</i>
        <BotDialogs projects={PROJECTS} project="lantern-cove" />
      </BotsContext>
    );
  }
  const byTestId = await renderWithMesa(<Screen />, bridge);
  const asked = (command: string) =>
    calls.filter((args) => args.slice(1).join(' ').startsWith(command));
  return { byTestId, views, asked };
}
const named = (label: string) =>
  document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;
const button = (text: string) =>
  [
    ...document.querySelectorAll<HTMLElement>(
      'button, [role="menuitem"], [role="menuitemcheckbox"]',
    ),
  ].find((each) => each.textContent?.trim() === text);
/** The pause after which a change is checked, and its answer. */
const settled = () => act(async () => new Promise((done) => setTimeout(done, 250)));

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

test('the open bot unfolds its chat and workers until it is folded, which is remembered', async () => {
  const threads = [{ channel: 'harbour', text: 'is CI red for you?', at: home.startedAt }];
  const open = () => show([{ ...scout, threads }, standup], [home, worker]);
  let { byTestId, views } = await open();
  expect(byTestId('bot-thread').map((row) => row.title)).toEqual([
    'Home chat',
    'Fix the tide clock',
    '#harbour: is CI red for you?',
  ]);
  expect(byTestId('bot-thread')[1]?.getAttribute('aria-current')).toBe('page');
  await click(byTestId('bot-thread')[1]);
  expect(views).toEqual([{ kind: 'session', id: 'bbbbbbbb' }]);
  await click(named('Fold Scout'));
  expect(byTestId('bot-thread')).toHaveLength(0);
  ({ byTestId, views } = await open());
  expect(byTestId('bot-thread')).toHaveLength(0);
  await click(named('Unfold Scout'));
  expect(byTestId('bot-thread')).toHaveLength(3);
});

test('bots are found by name and by what they are doing', async () => {
  const { byTestId } = await show([scout, standup], [home, worker]);
  const shown = () => byTestId('sidebar-bot').map((row) => row.dataset.bot);
  await click(named('Search bots'));
  await fill(named('Bot name') as HTMLInputElement, 'daily st');
  expect(shown()).toEqual(['daily-standup']);
  await press(named('Bot name'), 'Escape');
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

test('bots that cannot be read leave their sessions under Projects', async () => {
  const listed = async (answers = {}) =>
    (await show([scout], [home, worker], answers)).byTestId('in-projects')[0]?.textContent;
  expect(await listed()).toBe('0');
  expect(
    await listed({ 'bots list': () => failure('bots.yaml does not parse', 'invalid_config') }),
  ).toBe('2');
});

test('with no bots the group is its header and New bot', async () => {
  const { byTestId } = await show([]);
  expect(byTestId('sidebar-group')[0]?.querySelectorAll('button')).toHaveLength(2);
  expect(named('New bot')).toBeDefined();
});

test('a goal alone makes a bot, named and drawn from it, and opens its chat', async () => {
  const { byTestId, views, asked } = await show([testBot('keeps-ci-main')], [], {
    'bots create': (args) => envelope({ ...testBot(args.at(-1) ?? ''), receipt: null }),
  });
  await click(named('New bot'));
  const create = () => byTestId('new-bot-create')[0] as HTMLButtonElement;
  expect(create().disabled).toBe(true);
  await fill('new-bot-goal', 'Keeps CI on main green');
  await settled();
  expect(document.getElementById('new-bot-name-note')?.textContent).toBe('Named keeps-ci-main-2');
  expect(byTestId('new-bot-dialog')[0]?.querySelector('[data-avatar="owl-teal"]')).not.toBeNull();
  await fill('new-bot-name', 'Keeps CI main');
  expect(create().disabled).toBe(true);
  await fill('new-bot-name', '');
  await choose(named('Agent and model'), 'claude opus');
  await click(create());
  expect(asked('bots create')).toEqual([
    [
      '--json',
      'bots',
      'create',
      '--purpose=Keeps CI on main green',
      '--project=lantern-cove',
      '--agent=claude',
      '--model=opus',
      '--',
      'keeps-ci-main-2',
    ],
  ]);
  expect(byTestId('new-bot-dialog')).toHaveLength(0);
  expect(views).toEqual([{ kind: 'session', id: 'cccccccc' }]);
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
  await choose(named('Model'), 'opus');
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
    ['--json', 'bots', 'set', '--widen', '--', 'scout', 'model', 'opus', 'permissionMode', 'trust'],
  ]);
  expect(asked('bots set --').filter((args) => !args.includes('--check'))).toHaveLength(1);
  expect(byTestId('edit-bot-dialog')).toHaveLength(0);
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
