// @vitest-environment happy-dom
import type { Bot, BotDetail } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import {
  choose,
  click,
  deferred,
  envelope,
  failure,
  fill,
  PROJECTS,
  pick,
  press,
  testBot,
  testBotDetail,
} from '@/lib/testing';
import { settled } from '../../botsFixture';
import { button, named, openPage, panel, scout, showPanel } from '../panelTesting';

beforeEach(() => localStorage.clear());

type Answers = Parameters<typeof showPanel>[1];
/** The panel of `bot`, whose `bots set` keeps what it is given; `--check` answers `check`. */
async function show(bot: Bot = scout, check: object = {}, answers: Answers = {}) {
  let detail = testBotDetail(bot);
  const shown = await showPanel(
    { bot },
    {
      projects: () => envelope(PROJECTS),
      'bots show': () => envelope(detail),
      'bots set': (args) => {
        if (args.includes('--check')) return envelope({ changes: [], widens: [], ...check });
        const [, ...words] = args.slice(args.indexOf('--') + 1);
        for (let at = 0; at < words.length; at += 2)
          detail = {
            ...detail,
            [words[at] as keyof BotDetail]: ['advises', 'passTo', 'notices'].includes(
              words[at] ?? '',
            )
              ? words[at + 1]?.split(',')
              : words[at + 1],
          };
        return envelope({ ...detail, changes: [], widens: [], receipt: null, ...check });
      },
      ...answers,
    },
  );
  /** Each change that was saved, without the checks before it. */
  const saved = () =>
    shown
      .asked('bots set')
      .filter((args) => !args.includes('--check'))
      .map((args) => args.slice(2));
  return { ...shown, saved };
}
const title = () => document.querySelector('[data-testid="bot-settings"] h2')?.textContent;
const blur = async (id: string) => {
  document.getElementById(id)?.focus();
  await press(document.getElementById(id), 'Enter');
  await settled();
};

test('the gear opens the settings in the panel: each with its value, a page of its own, and Back', async () => {
  await show({ ...scout, budgetUsdPerWeek: 8, model: 'sonnet' });
  await click(named('Settings'));
  expect(title()).toBe('Settings');
  const groups = [...(panel()?.querySelectorAll('[data-testid="bot-settings"] h3') ?? [])];
  expect(groups.map((group) => group.textContent)).toEqual([
    'Runs with',
    'How it works',
    'Who can reach it',
    'What it can use',
    'In Mesa',
  ]);
  expect(button('Project', panel())?.textContent).toBe('Projectlantern-cove');
  // One value or one switch has no page: it is changed here.
  expect((document.getElementById('bot-budget') as HTMLInputElement).value).toBe('8');
  expect(button('Notifications', panel())?.textContent).toBe('NotificationsAll on');
  await click(button('Workers', panel()));
  expect(title()).toBe('Workers');
  expect(document.activeElement?.textContent).toBe('Workers');
  await click(button('Back to settings'));
  expect(title()).toBe('Settings');
  await click(button('Back to Scout'));
  expect(named('Bot')?.textContent).toBe('HomeGoalsChatsDashboard');
});

test('a change is saved at once, and says that it waits for the next session', async () => {
  const { saved } = await show(scout, { changes: [{ key: 'model', applies: 'next-session' }] });
  await openPage('Agent and model');
  await pick(document.getElementById('bot-model'), 'Sonnet 9.1');
  await settled();
  expect(saved()).toEqual([['--', 'scout', 'model', 'sonnet']]);
  expect(panel()?.textContent).toContain('Waits for its next session');
});

test('a bot that uses no workers for code says so on its page and in the list', async () => {
  const { saved } = await show(scout, {
    changes: [{ key: 'usesWorkers', applies: 'next-session' }],
  });
  await openPage('Workers');
  await click(document.getElementById('bot-uses-workers') ?? undefined);
  await settled();
  expect(saved()).toEqual([['--', 'scout', 'usesWorkers', 'false']]);
  expect(panel()?.textContent).toContain('does code work itself, in a worktree of its own');
  expect(panel()?.textContent).toContain('Waits for its next session');
});

test('text is saved when it is left, put back by Escape, and a refused one says why', async () => {
  const { saved } = await show(
    scout,
    {},
    {
      'bots set': (args) =>
        args.includes('--check')
          ? failure('there is a bot named tide already')
          : envelope({ changes: [], widens: [] }),
    },
  );
  await openPage('Scout');
  await fill('bot-name', 'Nobody');
  await press(document.getElementById('bot-name'), 'Escape');
  expect((document.getElementById('bot-name') as HTMLInputElement).value).toBe('scout');
  await fill('bot-name', 'Tide');
  await blur('bot-name');
  expect(panel()?.textContent).toContain('there is a bot named tide already');
  expect(saved()).toEqual([]);
});

test('renamed, its page stays while its session still has the old name', async () => {
  let name = 'scout';
  const now = () => ({ ...scout, name });
  const { asked } = await show(
    scout,
    {},
    {
      'bots list': () => envelope([now()]),
      'bots show': () => envelope(testBotDetail(now())),
      'bots set': (args) => {
        if (!args.includes('--check')) name = 'tide';
        return envelope({ ...now(), changes: [], widens: [], receipt: null });
      },
    },
  );
  await openPage('Scout');
  await fill('bot-name', 'Tide');
  await blur('bot-name');
  await settled();
  expect(asked('bots show').at(-1)?.at(-1)).toBe('tide');
  expect(title()).toBe('Name and purpose');
});

test('what lets it do more unasked is saved only after a yes', async () => {
  const { saved, byTestId } = await show(scout, { widens: ['permissionMode'] });
  await openPage('Permissions');
  await click(byTestId('choice-trust')[0]);
  await settled();
  const warning = () => byTestId('bot-widens')[0];
  expect(warning()?.textContent).toContain('Scout and its workers will stop asking you');
  expect(saved()).toEqual([]);
  await click(button('Cancel', warning()));
  await settled();
  expect(warning()).toBeUndefined();
  await click(byTestId('choice-read')[0]);
  await settled();
  expect(warning()?.textContent).toContain('Scout will answer without asking you');
  expect((button('Save', warning()) as HTMLButtonElement).disabled).toBe(true);
  await click(warning()?.querySelector<HTMLElement>('[role="checkbox"]') ?? undefined);
  await click(button('Save', warning()));
  await settled();
  expect(saved()).toEqual([['--widen', '--', 'scout', 'permissionMode', 'read']]);
});

const reads = (read: object): Answers => ({
  agents: () => envelope({ claude: { bots: { read, appsOff: { chatOnly: false } } } }),
});

test('read only says what its agent does differently in it', async () => {
  const note = 'A command you once allowed still runs';
  await show({ ...scout, permissionMode: 'read' }, {}, reads({ chatOnly: true, note }));
  await openPage('Permissions');
  expect(panel()?.textContent).toContain(`${note}.`);
  expect(panel()?.textContent).toContain('its sessions always open as a Chat');
});

test('read only is there and off, with why, where the installed agent cannot start in it', async () => {
  const { byTestId } = await show(
    scout,
    {},
    reads({ chatOnly: false, why: 'it needs a later version' }),
  );
  await openPage('Permissions');
  expect(byTestId('choice-read')[0]?.hasAttribute('disabled')).toBe(true);
  expect(panel()?.textContent).toContain('Not offered here: it needs a later version.');
});

test('a change taken back while it is being saved is saved back too', async () => {
  const first = deferred();
  const sent: string[] = [];
  await show(
    scout,
    {},
    {
      'bots set': (args) => {
        if (args.includes('--check')) return envelope({ changes: [], widens: [] });
        sent.push(args.at(-1) ?? '');
        const reply = envelope({ ...scout, changes: [], widens: [], receipt: null });
        return sent.length === 1 ? first.promise : reply;
      },
    },
  );
  await openPage('Notifications');
  const notifications = document.getElementById('bot-notifications') ?? undefined;
  await click(notifications);
  await click(notifications);
  expect(sent).toEqual(['true']);
  first.resolve(envelope({ ...scout, changes: [], widens: [], receipt: null }));
  await settled();
  expect(sent).toEqual(['true', 'false']);
});

test('a bot sends the notices it is set to, and says when a question goes unheard', async () => {
  const { saved } = await show({ ...scout, notices: ['needs-you', 'failed'] });
  await openPage('Notifications');
  const at = (kind: string) => document.getElementById(`bot-notices-${kind}`) ?? undefined;
  const unheard = () => panel()?.textContent?.includes('You will not hear when it asks');
  expect(at('finished')?.getAttribute('aria-checked')).toBe('false');
  expect(unheard()).toBe(false);
  await click(at('needs-you'));
  expect(unheard()).toBe(true);
  expect(saved()).toEqual([['--', 'scout', 'notices', 'failed']]);

  await show({ ...scout, muted: true });
  await openPage('Notifications');
  expect(at('failed')?.hasAttribute('disabled')).toBe(true);
  expect(unheard()).toBe(true);
});

test('an advisor is picked with what it checks; an advisor has its mode and its projects', async () => {
  const advisor = testBot('harbour-advisor', { advisorLines: 400 });
  const { saved } = await show(scout, {}, { 'bots list': () => envelope([scout, advisor]) });
  await openPage('Advisor');
  await choose(document.getElementById('bot-advisor') ?? undefined, 'harbour-advisor');
  await settled();
  expect(saved()).toEqual([['--', 'scout', 'advisor', 'harbour-advisor']]);

  const sage = { ...scout, advisorMode: 'questions' as const, advisorLines: 400 };
  const own = await show(sage);
  await openPage('Advisor');
  await click(own.byTestId('choice-plans')[0]);
  await settled();
  await choose(document.getElementById('bot-advises') ?? undefined, 'all');
  await settled();
  expect(own.saved()).toEqual([
    ['--', 'scout', 'advisorMode', 'plans'],
    ['--', 'scout', 'advises', 'all'],
  ]);
  expect(document.getElementById('bot-advisor-lines')).not.toBeNull();
});

test('a bot without a project is offered one where its connectors are', async () => {
  await show(testBot('scout'));
  await openPage('Where it can be asked');
  await click(button('Choose a project'));
  expect(title()).toBe('Project');
});

test('a change that waits for a yes holds back no other, and Cancel takes only that one back', async () => {
  const { saved, byTestId } = await show(
    scout,
    {},
    {
      'bots set': (args) => {
        const widens =
          args.includes('--check') && args.includes('maxWorkers') ? ['maxWorkers'] : [];
        return envelope({ ...scout, changes: [], widens, receipt: null });
      },
    },
  );
  await openPage('Workers');
  await click(named('More workers'));
  await settled();
  expect(byTestId('bot-widens')).toHaveLength(1);
  await pick(document.getElementById('bot-worker-model'), 'Sonnet 9.1');
  await settled();
  expect(saved()).toEqual([['--', 'scout', 'workerModel', 'sonnet']]);
  await click(button('Cancel', byTestId('bot-widens')[0]));
  expect(byTestId('bot-widens')).toHaveLength(0);
  expect(saved()).toHaveLength(1);
});

test('with its projects not chosen yet, an advisor saves its other settings, and never an empty limit', async () => {
  const advisor = { ...testBot('scout'), advisorMode: 'questions' as const, advisorLines: 400 };
  const { saved, byTestId } = await show(advisor);
  await openPage('Advisor');
  await choose(document.getElementById('bot-advises') ?? undefined, 'chosen');
  await click(byTestId('choice-plans')[0]);
  await settled();
  expect(saved()).toEqual([['--', 'scout', 'advisorMode', 'plans']]);
  await fill('bot-advisor-lines', '');
  await blur('bot-advisor-lines');
  expect(panel()?.textContent).toContain('Enter a number of lines, 1 or more.');
  expect(saved()).toHaveLength(1);
});

test('text typed while the one before it is being saved stays, and its Escape stays in the field', async () => {
  const first = deferred();
  let purpose = 'Keeps CI on main green.';
  await show(
    scout,
    {},
    {
      'bots show': () => envelope({ ...testBotDetail(scout), purpose }),
      'bots set': async (args) => {
        if (args.includes('--check')) return envelope({ changes: [], widens: [] });
        await first.promise;
        purpose = String(args.at(-1));
        return envelope({ ...scout, changes: [], widens: [], receipt: null });
      },
    },
  );
  await openPage('Scout');
  const field = () => document.getElementById('bot-purpose') as HTMLTextAreaElement;
  await act(async () => field().focus());
  await fill('bot-purpose', 'Watches the tide.');
  await act(async () => field().blur());
  await act(async () => field().focus());
  await fill('bot-purpose', 'Watches the tide and the');
  first.resolve(envelope({}));
  await settled();
  expect(field().value).toBe('Watches the tide and the');
  await press(field(), 'Escape');
  expect(field().value).toBe('Watches the tide.');
  expect(document.activeElement).toBe(field());
});

test('what it may do with the other bots is off until the person turns it on', async () => {
  const { saved } = await show(
    scout,
    {},
    { 'bots list': () => envelope([scout, testBot('reef'), testBot('gull')]) },
  );
  await click(named('Settings'));
  expect(button('Other bots', panel())?.textContent).toBe('Other botsNothing');
  await click(button('Other bots', panel()));
  await click(document.getElementById('bot-overview') as HTMLElement);
  await settled();
  await click(document.getElementById('bot-pass-bot-reef') as HTMLElement);
  await settled();
  expect(saved()).toEqual([
    ['--', 'scout', 'overview', 'true'],
    ['--', 'scout', 'passTo', 'bot-reef'],
  ]);
});
