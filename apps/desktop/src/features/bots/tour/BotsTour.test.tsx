// @vitest-environment happy-dom
import type { Bot, Config } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { App } from '@/app/App';
import {
  click,
  envelope,
  fakeBridge,
  itemGroups,
  managedRow,
  PROJECTS,
  press,
  renderWithMesa,
  testBot,
  testBotDetail,
} from '@/lib/testing';
import { button, named, settled } from '../botsFixture';

beforeEach(() => localStorage.clear());

const scout = testBot('ci-failures', { project: 'lantern-cove' });
const home = managedRow('aaaaaaaa', { bot: 'ci-failures', home: true });
const template = {
  id: 'ci-failures',
  group: 'Releases',
  name: 'CI failures',
  pitch: 'Says why a check failed.',
  purpose: 'Watch the checks.',
  does: ['Reads each failed check'],
  goals: [{ text: 'Main stays green' }],
  rules: [
    {
      name: 'checks-failed',
      says: 'When a check fails',
      note: 'Reads it',
      when: 'pr',
      checkIn: false,
    },
    {
      name: 'weekly',
      says: 'Fridays at 09:00',
      note: 'Writes to you',
      when: 'cron',
      checkIn: true,
    },
  ],
  needs: [],
  skills: [],
  permissionMode: 'trust',
  source: 'shipped',
  available: true,
};

const unconnected = {
  ...template,
  needs: [{ need: 'forge', label: 'GitHub or Bitbucket', ready: false, why: 'no origin', fix: '' }],
  available: false,
};

/** The App with the tour `botsTour` and the bots `had`; creating one adds ci-failures. */
async function render(
  botsTour: 'pending' | 'dismissed',
  had: Bot[] = [],
  connected = true,
  company: Partial<Config> = {},
  scheduler = true,
) {
  const base = ((await fakeBridge().bridge(['--json', 'config'])) as { data: Config }).data;
  const state = { botsTour, bots: had };
  const { bridge, calls } = fakeBridge({
    config: () =>
      envelope({
        ...base,
        ...company,
        onboarding: { ...base.onboarding, botsTour: state.botsTour },
      }),
    'config set': (args) => {
      if (args.at(-2) === 'onboarding.botsTour') state.botsTour = JSON.parse(args.at(-1) ?? '');
      return envelope({});
    },
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([home]),
    'bots list': () => envelope(state.bots),
    'bots avatars': () => envelope({ animals: [], colors: [], ids: [], pick: 'owl-teal' }),
    'bots templates': () =>
      envelope({ templates: [connected ? template : unconnected], broken: [] }),
    'bots create': () => {
      state.bots = [scout];
      return envelope({ ...testBotDetail(scout), receipt: null });
    },
    'bots show': () => envelope(testBotDetail(scout)),
    'bots items': () => envelope(itemGroups(scout.name, [])),
    'bots proposals': () => envelope([]),
    'prs setup': () =>
      envelope([
        { project: 'lantern-cove', provider: null, state: null },
        { project: 'tide', provider: 'github', state: 'ready' },
      ]),
    'automations status': () => envelope({ loaded: scheduler, installed: scheduler, runs: [] }),
    'automations add': () => envelope({ receipt: null }),
    'slack status': () => envelope({ connected: false, status: 'disconnected' }),
    'slack manifest': () =>
      envelope({ manifest: 'name: Mesa', link: 'https://api.slack.com/apps' }),
  });
  await renderWithMesa(<App />, bridge);
  const ran = (command: string) =>
    calls.filter((args) => args.slice(1).join(' ').startsWith(command));
  return { ran };
}
const welcome = () => document.querySelector('[data-testid="bots-tour-dialog"]');
const note = () => document.querySelector('[data-testid="bots-tour"]')?.textContent ?? '';
const tab = () => document.querySelector('[aria-label="Bot"] [aria-selected="true"]')?.textContent;

test('the tour makes the first bot, gives it a routine, and shows Slack and pull requests', async () => {
  const { ran } = await render('pending');
  expect(welcome()?.textContent).toContain('Ask it from Slack');
  await click(button('Make my first bot'));
  expect(ran('config set -- onboarding.botsTour "dismissed"')).toHaveLength(1);
  expect(welcome()).toBeNull();
  expect(note()).toContain('Step 1 of 5');

  await settled();
  await click(button('Continue'));
  await settled();
  // On the project that is connected, with the rule it is for switched on and its schedule off.
  expect(ran('bots create')[0]).toEqual(
    expect.arrayContaining(['--template=ci-failures', '--project=tide', '--enable=checks-failed']),
  );
  expect(note()).toContain('Say hi to Ci failures');
  await click(button('Continue'));
  expect(tab()).toBe('Schedule');

  await click(button('Set up a morning question'));
  const field = (id: string) => document.querySelector<HTMLInputElement>(`#automation-${id}`);
  expect(field('name')?.value).toBe('ci-failures morning');
  expect(field('repeat')?.value).toBe('weekdays');
  await click(button('Add rule'));
  const rule = JSON.parse(String(ran('automations add')[0]?.at(-1)));
  expect(rule).toMatchObject({ bot: 'ci-failures', cron: '0 9 * * 1-5', run: 'ask' });
  expect(note()).toContain('Its routine is set');

  await click(button('Continue'));
  expect(tab()).toBe('Connectors');
  expect(note()).toContain('@Mesa ci-failures');
  await click(button('Connect Slack'));
  expect(document.querySelector('[data-testid="slack-setup"]')).not.toBeNull();
  await click(button('Cancel'));
  await click(button('Continue'));
  expect(note()).toContain('@mesa ci-failures');
  await click(button('Done'));
  expect(note()).toBe('');
});

test('with nothing connected, a template is still filled in, with the way to connect it and back', async () => {
  const { ran } = await render('pending', [], false);
  await click(button('Make my first bot'));
  await settled();
  const missing = () => document.querySelector('[data-testid="new-bot-missing"]');
  expect(missing()?.textContent).toContain('once this is connected: GitHub or Bitbucket');
  await click(button('Connect GitHub or Bitbucket'));
  expect(missing()).toBeNull();
  expect(note()).toContain('Connect it here, then carry on');
  await click(button('Back to my bot'));
  await settled();
  expect(missing()).not.toBeNull();
  await click(button('Continue'));
  await settled();
  expect(ran('bots create')[0]).toEqual(
    expect.arrayContaining(['--template=ci-failures', '--enable=checks-failed', '--connect-later']),
  );
  expect(note()).toContain('Step 2 of 5');
});

test('Not now keeps it away', async () => {
  const { ran } = await render('pending');
  await click(button('Not now'));
  expect(welcome()).toBeNull();
  expect(ran('config set -- onboarding.botsTour "dismissed"')).toHaveLength(1);
});

test('closing New bot ends the tour', async () => {
  await render('pending');
  await click(button('Make my first bot'));
  await click(button('Cancel'));
  expect(note()).toBe('');
});

test('with a bot there already, the tour starts in its chat', async () => {
  await render('pending', [scout]);
  await click(button('Show me with Ci failures'));
  await settled();
  expect(note()).toContain('Step 2 of 5');
  await click(named('End the tour'));
  expect(note()).toBe('');
});

test('a dismissed tour does not show', async () => {
  await render('dismissed');
  expect(welcome()).toBeNull();
});

test('with bots turned off by a company, nothing offers one and nothing is installed', async () => {
  const off = {
    managed: ['bots.enabled', 'org.name'],
    managedOnly: { org: { name: 'Larkfield' }, bots: { enabled: false } },
  } as Partial<Config>;
  const line = 'Larkfield turned bots off.';
  const { ran } = await render('pending', [], true, off, false);
  expect(welcome()).toBeNull();
  expect(document.querySelector('[data-testid="scheduler-step"]')).toBeNull();
  expect(document.querySelector('[data-testid="starter-bot"]')).toBeNull();
  expect(named('New bot')).toBeUndefined();
  expect(document.body.textContent).toContain(line);
  // The palette still has it: it says why, and opens nothing.
  await press(document.body, 'k', { metaKey: true });
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="option"]')].find((each) =>
      each.textContent?.includes('New bot'),
    ),
  );
  expect(document.querySelector('[data-testid="new-bot-dialog"]')).toBeNull();
  const toasts = [...document.querySelectorAll('[data-testid="toast"]')];
  expect(toasts.map((toast) => toast.textContent).join()).toContain(line);
  expect(ran('automations install')).toEqual([]);
  expect(ran('bots create')).toEqual([]);
});

test('with bots turned off by a company, the ones there are stay in the sidebar', async () => {
  const off = { managed: ['bots.enabled'], managedOnly: { bots: { enabled: false } } };
  await render('pending', [scout], true, off as Partial<Config>, false);
  expect(welcome()).toBeNull();
  expect(named('Bots')?.textContent).toContain('Ci failures');
  expect(document.body.textContent).toContain('Your company turned bots off.');
});
