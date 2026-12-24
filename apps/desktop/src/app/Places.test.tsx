// @vitest-environment happy-dom
import type { MachineList } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import {
  button,
  click,
  envelope,
  failure,
  fakeBridge,
  fakeMachines,
  fakePlatform,
  fill,
  managedRow,
  PROJECTS,
  renderWithMesa,
  toastTexts,
} from '@/lib/testing';
import { HEALTHY } from '@/lib/testing/healthy';
import { App } from './App';
import { Places } from './Places';

const BOX = { name: 'tide-box', alias: 'tide-box', profile: 'default' };
const COMPANY = { companyRules: 'not_applied', company: 'Lantern Cove' } as const;

beforeEach(() => localStorage.clear());

/** The app with one machine, each place over its own fake mesa. */
async function open(
  list: Partial<MachineList> = {},
  there: Parameters<typeof fakeBridge>[0] = {},
  here: Parameters<typeof fakeBridge>[0] = {},
) {
  const known = { machines: [BOX], version: '1.4.0', ...list };
  const mac = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa', { name: 'On the Mac' })]),
    'machines list': () => envelope(known),
    ...here,
  });
  const box = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('bbbbbbbb', { name: 'On the box' })]),
    resize: () => envelope({}),
    ...there,
  });
  const machines = fakeMachines();
  const platform = fakePlatform({ machines: machines.host });
  const byTestId = await renderWithMesa(
    <Places hosts={{ bridge: (name) => (name ? box : mac).bridge, platform: () => platform }}>
      <App />
    </Places>,
    mac.bridge,
    platform,
  );
  const say = (...news: Parameters<typeof machines.say>) => act(async () => machines.say(...news));
  return { byTestId, mac, box, machines, platform, say };
}
const choice = (name: string) =>
  [...document.querySelectorAll<HTMLElement>('[data-testid="place-choice"]')].find((each) =>
    each.textContent?.startsWith(name),
  );
/** The session's own buttons sit in one fieldset, which turns them off together. */
const actionsOff = () =>
  document.querySelector('[aria-label="Session actions"]')?.closest('fieldset')?.disabled;
const sessions = () =>
  [...document.querySelectorAll<HTMLElement>('[data-testid="sidebar-session"]')].map(
    (card) => card.dataset.sessionId,
  );

test('the profile menu switches the window to a machine, and never shows both', async () => {
  const look = { theme: 'dark', font: 'system', fontSize: 14, density: 'comfortable' };
  const config = (HEALTHY.config?.([]) as { data: object } | undefined)?.data;
  const { byTestId, machines, mac, box, say } = await open(
    {},
    {},
    { config: () => envelope({ ...config, appearance: { ...look, colorVision: 'default' } }) },
  );
  expect(sessions()).toEqual(['aaaaaaaa']);
  await click(choice('tide-box'));
  expect(machines.calls).toEqual(['show tide-box']);
  expect(byTestId('machine-door')[0]?.textContent).toContain('Connecting');
  expect(document.documentElement.dataset.theme).toBe('dark');
  expect(box.calls).toEqual([]);
  const asked = mac.calls.length;

  await say('tide-box', 'connected');
  expect(sessions()).toEqual(['bbbbbbbb']);
  expect(byTestId('profile-button-machine')[0]?.textContent).toBe('tide-boxConnected');
  expect(byTestId('machine-bar')).toEqual([]);
  // Another profile is another launch of the app, on this Mac.
  expect(byTestId('new-profile')).toEqual([]);
  // Of the Mac's own Mesa nothing is asked but its list of machines and its notifications.
  expect(
    mac.calls.slice(asked).filter(([, group]) => group !== 'machines' && group !== 'notifications'),
  ).toEqual([]);

  await click(choice('This Mac'));
  expect(machines.calls.at(-1)).toBe('show this Mac');
  expect(sessions()).toEqual(['aaaaaaaa']);
});

test('a session on a machine says so in its header, not in its row', async () => {
  const { byTestId, say } = await open();
  await click(choice('tide-box'));
  await say('tide-box', 'connected');
  expect(byTestId('sidebar-session')[0]?.textContent).not.toContain('tide-box');
  await click(byTestId('sidebar-session')[0]);
  expect(byTestId('session-machine')[0]?.textContent).toBe('tide-box');
});

test('while a machine is away, Restore all and the bot suggestions are off', async () => {
  const at = '2026-09-27T12:00:00.000Z';
  const lastState = { state: 'done', confidence: 1, at, source: 'tmux' } as const;
  const template = { id: 'ci-failures', name: 'CI failures', pitch: '', avatar: null };
  const { byTestId, say } = await open(
    {},
    {
      sessions: () => envelope([managedRow('bbbbbbbb', { alive: false, lastState })]),
      'bots list': () => envelope([]),
      'bots templates': () => envelope({ templates: [template], broken: [] }),
      'resume --all': () => envelope({ items: [] }),
    },
  );
  await click(choice('tide-box'));
  await say('tide-box', 'connected');
  const off = () =>
    [button('Restore all'), byTestId('starter-bot')[0], button('All templates')].map(
      (each) => each?.matches(':disabled') || each?.closest('fieldset')?.disabled,
    );
  expect(off()).toEqual([false, false, false]);
  await say('tide-box', 'away');
  expect(off()).toEqual([true, true, true]);
});

test('a machine that is away keeps what was read, greyed, with its actions off, until it is back', async () => {
  let away = false;
  const lost = { ok: false, error: { code: 'machine_away', message: 'tide-box is away' } };
  const { byTestId, machines, box, say } = await open(
    {},
    {
      sessions: () => (away ? lost : envelope([managedRow('bbbbbbbb')])),
      projects: () => (away ? lost : envelope(PROJECTS)),
    },
  );
  await click(choice('tide-box'));
  await say('tide-box', 'connected');
  await click(byTestId('sidebar-session')[0]);
  away = true;
  await say('tide-box', 'away');
  const bar = byTestId('machine-bar')[0];
  expect(bar?.textContent).toMatch(
    /Not connected to tide-box\. Trying again\. What you see was read at .+ Actions are off until it is back\./,
  );
  expect(sessions()).toEqual(['bbbbbbbb']);
  expect(byTestId('sidebar-session')[0]?.textContent).toContain('Read at');
  expect(actionsOff()).toBe(true);
  // Nothing on screen names how it is reached.
  expect(document.body.textContent).not.toMatch(/ssh|mesa serve/i);

  await click(button('Connect'));
  expect(machines.calls.at(-1)).toBe('connect tide-box');
  await say('tide-box', 'reconnecting');
  expect(byTestId('machine-bar')[0]?.querySelector('button')?.textContent).toBe('Connecting');

  away = false;
  const asked = box.calls.length;
  await say('tide-box', 'connected');
  expect(byTestId('machine-bar')).toEqual([]);
  expect(toastTexts(byTestId)).toEqual([]);
  expect(box.calls.slice(asked).map(([, group]) => group)).toContain('projects');
  expect(actionsOff()).toBe(false);
});

test('a machine that never answers offers Connect and the way back', async () => {
  const { byTestId, say } = await open();
  await click(choice('tide-box'));
  await say('tide-box', 'away', null);
  expect(byTestId('machine-door')[0]?.textContent).toContain('Not connected');
  await click(button('Back to your Mac'));
  expect(sessions()).toEqual(['aaaaaaaa']);
});

test('versions that differ are said, with an update of the machine', async () => {
  const { byTestId, box, say } = await open(
    {},
    { 'update install': () => envelope({ outcome: 'installed', latest: '1.4.0' }) },
  );
  await click(choice('tide-box'));
  await say('tide-box', 'connected', '1.3.0');
  expect(byTestId('machine-bar')[0]?.textContent).toContain(
    'Your Mac has Mesa 1.4.0. tide-box has 1.3.0.',
  );
  await click(button('Update tide-box'));
  expect(box.calls).toContainEqual(['--json', 'update', 'install']);
  expect(toastTexts(byTestId)).toEqual(['tide-box has Mesa 1.4.0 now']);
});

test("a company's rules are said to stop at the machine, with nothing to dismiss", async () => {
  const { byTestId, say } = await open({ machines: [{ ...BOX, ...COMPANY }], ...COMPANY });
  expect(byTestId('rules-note')).toEqual([]);
  await click(choice('tide-box'));
  await say('tide-box', 'connected');
  expect(byTestId('rules-note')[0]?.textContent?.trim()).toBe(
    "Lantern Cove's rules do not apply here",
  );
  expect(byTestId('rules-note')[0]?.querySelector('button')).toBeNull();
});

test('adding a machine picks a name from the SSH config and goes on with its setup', async () => {
  const { byTestId, mac, machines } = await open(
    { machines: [], ...COMPANY },
    {},
    {
      'machines hosts': () => envelope(['tide-box', 'shore']),
      'machines add': () => envelope(BOX),
      'machines setup': () => failure('tide-box answers, but SSH does not let you in.'),
    },
  );
  await click(byTestId('add-machine')[0]);
  await click(byTestId('way-pick')[0]);
  expect(byTestId('rules-notice')[0]?.textContent).toContain(
    "Lantern Cove's rules do not apply on this machine. They hold on your Mac only.",
  );
  await fill('machine-profile', 'work');
  await click(byTestId('submit-machine')[0]);
  expect(mac.calls).toContainEqual([
    '--json',
    'machines',
    'add',
    '--machine-profile=work',
    '--',
    'tide-box',
  ]);
  const dialog = byTestId('machine-dialog')[0];
  expect(dialog?.textContent).toContain('Set up tide-box');
  expect(dialog?.querySelector('[role="alert"]')?.textContent).toContain('does not let you in');
  expect(machines.calls).toEqual([]);
});

test('a refused machine says why and stays in the dialog', async () => {
  const { byTestId } = await open(
    { machines: [] },
    {},
    {
      'machines hosts': () => envelope(['tide-box']),
      'machines add': () => failure('the settings of your company cannot be read'),
    },
  );
  await click(byTestId('add-machine')[0]);
  await click(byTestId('way-pick')[0]);
  await click(byTestId('submit-machine')[0]);
  expect(byTestId('machine-dialog')[0]?.querySelector('[role="alert"]')?.textContent).toBe(
    'the settings of your company cannot be read',
  );
});

test('news of the vault reads the list of machines again', async () => {
  const { mac, machines } = await open();
  const lists = () =>
    mac.calls.filter((call) => call.includes('list') && call.includes('machines'));
  const before = lists().length;
  await act(async () => machines.vault('tide-box'));
  expect(lists()).toHaveLength(before + 1);
});

test('after a loss, actions and what was said wait until the sessions are read again', async () => {
  let answer: (() => void) | undefined;
  let holds = false;
  const { byTestId, box, say } = await open(
    {},
    {
      sessions: async () => {
        if (holds) await new Promise<void>((go) => (answer = go));
        return envelope([managedRow('bbbbbbbb')]);
      },
    },
  );
  await click(choice('tide-box'));
  await say('tide-box', 'connected');
  await click(byTestId('sidebar-session')[0]);
  expect(actionsOff()).toBe(false);
  await say('tide-box', 'away');
  holds = true;
  const asked = box.calls.length;
  await say('tide-box', 'connected');
  expect(box.calls.slice(asked).map(([, group]) => group)).toContain('sessions');
  expect(actionsOff()).toBe(true);
  holds = false;
  await act(async () => answer?.());
  expect(actionsOff()).toBe(false);
});

test('a project cloned in the setup of the machine shown is in the sidebar, with its actions on', async () => {
  let cloned = false;
  const steps = () => [
    {
      id: 'project',
      title: 'A project',
      state: cloned ? 'done' : 'todo',
      line: '',
      commands: [],
      canSkip: true,
      needed: !cloned,
    },
  ];
  const { byTestId, mac, say } = await open(
    {},
    { projects: () => envelope(cloned ? PROJECTS : []), sessions: () => envelope([]) },
    {
      'machines setup': () =>
        envelope({ name: 'tide-box', terminal: 'ssh -t tide-box', left: 1, steps: steps() }),
      '--machine=tide-box projects clone': () => {
        cloned = true;
        return envelope({});
      },
    },
  );
  await click(choice('tide-box'));
  await say('tide-box', 'connected');
  const sidebar = () => document.querySelector('[data-testid="workspace-sidebar"]')?.textContent;
  const name = PROJECTS[0]?.label ?? '';
  expect(sidebar()).not.toContain(name);
  await click(byTestId('open-settings')[0]);
  await click(button('Machines'));
  await click(document.querySelector<HTMLElement>('[aria-label="Setup of tide-box"]') ?? undefined);
  await fill('setup-project', 'https://example.com/lantern/cove.git');
  await click(button('Clone it'));
  expect(mac.calls.some((call) => call.includes('clone'))).toBe(true);
  expect(sidebar()).toContain(name);
  expect(byTestId('machine-bar')).toEqual([]);
});

test('a machine with no vault yet offers its own setup, not the first run of a Mac', async () => {
  const none = failure('config.yaml not found; run mesa init --vault <path>');
  const { byTestId, say } = await open(
    {},
    { config: () => none, projects: () => none, sessions: () => envelope([]) },
    { 'machines setup': () => failure('tide-box answers, but SSH does not let you in.') },
  );
  await click(choice('tide-box'));
  await say('tide-box', 'connected');
  expect(byTestId('onboarding')).toEqual([]);
  expect(document.body.textContent).not.toContain('run mesa init');
  await click(byTestId('machine-go-on')[0]);
  expect(byTestId('machine-dialog')[0]?.textContent).toContain('Set up tide-box');
});

test('the one-time offers of a new profile never open over a machine', async () => {
  const base = (HEALTHY.config?.([]) as { data: { onboarding?: object } } | undefined)?.data;
  const fresh = {
    ...base,
    onboarding: {
      ...base?.onboarding,
      status: 'complete',
      botsTour: 'pending',
      phoneBeta: 'pending',
    },
  };
  const { byTestId, say } = await open({}, { config: () => envelope(fresh) });
  await click(choice('tide-box'));
  await say('tide-box', 'connected');
  expect(sessions()).toEqual(['bbbbbbbb']);
  expect(byTestId('bots-tour-dialog')).toEqual([]);
  expect(byTestId('phone-beta-dialog')).toEqual([]);
});
