// @vitest-environment happy-dom
import type { MachineMove, MachineMovePlan, MachineSetup } from '@mesa/core';
import { act, useState } from 'react';
import { beforeEach, expect, test, vi } from 'vitest';
import { createClient } from '@/lib/client';
import { PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import { button, click, envelope, failure, fakeBridge, renderWithMesa } from '@/lib/testing';
import { MachineDialog, type MachineView } from '../dialog/MachineDialog';
import { idOf } from './moveText';

beforeEach(() => localStorage.clear());

const agent = (id: 'claude' | 'antigravity', title: string, state: 'done' | 'todo') => ({
  id,
  title,
  state,
  line: '',
  commands: [],
  canSkip: true,
  needed: state !== 'done',
});
const done = (id: 'mesa' | 'tools' | 'stay') => ({ ...agent('claude', id, 'done'), id });
const setup: MachineSetup = {
  name: 'tide',
  terminal: 'ssh -t tide-pool',
  left: 1,
  steps: [
    done('mesa'),
    done('tools'),
    done('stay'),
    agent('claude', 'Claude Code', 'done'),
    agent('antigravity', 'Antigravity', 'todo'),
  ],
};
const unit = (kind: string, id: string, title = id) => ({ key: `${kind}:${id}`, kind, id, title });
const plan: MachineMovePlan = {
  machine: 'tide',
  profile: 'default',
  projects: ['reef'],
  without: [],
  vault: { state: 'goes' },
  goes: [
    { ...unit('project', 'reef'), bytes: 10, there: false, to: '/home/otter/src/reef' },
    { ...unit('session', 'aa000001', 'Lantern'), bytes: 10, there: false },
  ],
  asks: [{ ...unit('file', 'reef/.env'), why: 'it looks like a file with keys' }],
  stays: [],
  running: [unit('session', 'bb000001', 'Still trimming')],
  clashes: [{ ...unit('project', 'cove'), why: 'there is a project cove there already' }],
  careful: [{ key: 'session:aa000001', title: 'Lantern', why: 'a GitHub token is in its chat' }],
  connect: ['Codex'],
  notes: [],
  bytes: 2_000_000,
  free: 5_000_000_000,
  fits: true,
  move: null,
};
const moved = (over: Partial<MachineMove> = {}): MachineMove => ({
  id: 'm1',
  to: 'tide',
  at: '2026-01-01T10:00:00.000Z',
  projects: ['reef'],
  state: 'copied',
  take: [],
  without: [],
  connect: ['Codex'],
  used: false,
  progress: null,
  ...over,
});

async function open(
  answers: Parameters<typeof fakeBridge>[0],
  first: MachineView = { view: 'work', name: 'tide' },
) {
  const mac = fakeBridge({
    'machines setup': () => envelope(setup),
    'machines list': () => envelope({ machines: [], version: '0.0.1' }),
    'machines moves': () => envelope([]),
    'machines code': () =>
      envelope({
        machine: 'tide',
        terminal: 'ssh -t tide-pool',
        hosts: [],
        identity: { name: 'Ada', email: 'ada@example.com' },
        identityHere: { name: null, email: null },
        waits: [],
      }),
    projects: () =>
      envelope([
        { name: 'reef', path: '/src/reef' },
        { name: 'cove', path: '/src/cove' },
      ]),
    ...answers,
  });
  const show = vi.fn();
  const place = { ...THIS_MAC, mac: createClient(mac.bridge), show };
  function Opened() {
    const [view, setView] = useState(first);
    return (
      <PlaceContext value={place}>
        <MachineDialog view={view} onView={setView} onClose={() => {}} />
      </PlaceContext>
    );
  }
  const byTestId = await renderWithMesa(<Opened />, mac.bridge);
  const text = () => byTestId('machine-dialog')[0]?.textContent ?? '';
  const sent = (word: string) => mac.calls.filter((call) => call.includes(word));
  return { mac, text, show, sent };
}
/** Past the page that connects the code, which comes first after a copy. */
const pastCode = () => click(button('Go on'));
const tick = (label: string) =>
  click(
    [...document.querySelectorAll('label')]
      .find((each) => each.textContent?.startsWith(label))
      ?.querySelector<HTMLElement>('[role="checkbox"]') ?? undefined,
  );

test('everything goes in one press, and only a file that may hold keys waits for the person', async () => {
  let all: MachineMove[] = [];
  const { text, sent } = await open({
    'machines moves': () => envelope(all),
    'machines move': (args) => {
      if (args.includes('--yes')) all = [moved()];
      return envelope(plan);
    },
  });
  expect(text()).toContain('Everything on this Mac');
  expect(text()).toContain('2 of 2 projects, sessions, bots, automations and settings, notes');
  await click(button('Copy everything'));
  expect(text()).toContain('A file that may hold keys');
  expect(sent('--yes')).toEqual([]);
  await click(button('Leave it here'));
  expect(sent('--yes').map((call) => call.slice(3))).toEqual([
    ['--only=reef', '--only=cove', '--yes', '--', 'tide'],
  ]);
  expect(text()).toContain('Connect your code');
  await pastCode();
  expect(text()).toContain('Every copy was compared, and matches.');
  expect(text()).toContain('Not yet, I want to look first');
});

test('what is left out does not go, and a file goes only when the person says so', async () => {
  const { sent, text } = await open({ 'machines move': () => envelope(plan) });
  await click(button('Choose'));
  await tick('All projects');
  expect(text()).toContain('0 of 2 projects');
  await tick('reef');
  await tick('Bots, automations and settings');
  expect(text()).toContain('What you chose1 of 2 projects, sessions, notes');
  await click(button('Copy these'));
  await click(button('Copy it too'));
  expect(sent('--yes').map((call) => call.slice(3))).toEqual([
    ['--only=reef', '--without=settings', '--take=file:reef/.env', '--yes', '--', 'tide'],
  ]);
});

test('what stays and what is good to know can be read before anything is copied', async () => {
  const { text, sent } = await open({ 'machines move': () => envelope(plan) });
  await click(button('See what stays here, and what is good to know'));
  expect(text()).toContain('A GitHub token is in its chat.');
  expect(text()).toContain(
    'It has not ended. Stop it, or dismiss it if its terminal is gone, then copy again.',
  );
  expect(text()).toContain('Nothing there is written over.');
  expect(text()).toContain('To connect again on tide: Codex.');
  expect(text()).toContain('Mesa asks you before it copies this.');
  expect(sent('--yes')).toEqual([]);
});

test('a machine without room says so, and nothing is copied', async () => {
  let fits = false;
  const { text, sent } = await open({
    'machines move': () => envelope({ ...plan, asks: [], fits }),
  });
  await click(button('Copy everything'));
  expect(text()).toContain('tide has no room for all of it.');
  expect(sent('--yes')).toEqual([]);
  fits = true;
  await click(button('Try again'));
  expect(sent('--yes')).toHaveLength(1);
});

test('a copy that breaks off says why at its step, and goes on with what was decided', async () => {
  let there = false;
  const { text, sent } = await open({
    'machines moves': () => envelope([moved({ state: there ? 'copied' : 'copying' })]),
    'machines move': (args) => {
      if (!args.includes('--yes')) return envelope(plan);
      if (sent('--yes').length < 2) return failure('tide does not answer');
      there = true;
      return envelope(plan);
    },
  });
  await click(button('Go on'));
  await click(button('Copy it too'));
  expect(text()).toContain('tide does not answer');
  await click(button('Try again'));
  expect(sent('--dry-run')).toHaveLength(1);
  expect(sent('--yes')[1]).toContain('--take=file:reef/.env');
  await pastCode();
  expect(text()).toContain('tide has your work');
});

test('starting empty makes a vault there, copies nothing and opens the machine', async () => {
  const { sent, show } = await open({ 'machines vault new': () => envelope({ vault: '/v' }) });
  await click(button('Start empty'));
  expect(sent('new')).toHaveLength(1);
  expect(sent('move')).toEqual([]);
  expect(show).toHaveBeenCalledWith('tide');
});

test('a machine that Mesa is not on goes on connecting first', async () => {
  const { text } = await open({
    'machines setup': () => envelope({ ...setup, steps: [{ ...done('mesa'), state: 'todo' }] }),
    'machines connect': () =>
      envelope({ name: 'tide', to: 'tide', at: 'reach', why: 'no-answer', message: 'No answer.' }),
  });
  expect(button('Copy everything')).toBeUndefined();
  await click(button('Go on connecting'));
  expect(text()).toContain('Connecting tide');
});

test('a copy that runs shows how far it is', async () => {
  const progress = { at: 'project:reef', done: 1_000_000, all: 2_000_000 };
  const { text } = await open({
    'machines moves': () => envelope([moved({ state: 'copying', progress })]),
  });
  expect(text()).toContain('1.0 MB of 2.0 MB');
  expect(text()).toContain('Copy project reef');
  expect(button('Close, and let it go on')).toBeTruthy();
});

test('the machine opens only once this Mac went over to it', async () => {
  let ok = false;
  const { show } = await open({
    'machines moves': () => envelope([moved()]),
    'machines moves use': () =>
      ok
        ? envelope({ machine: 'tide', bots: ['scout'], automations: [], failed: [] })
        : failure('The bots could not be paused'),
  });
  const use = () =>
    click(
      [...document.querySelectorAll('button')].find((b) => b.textContent?.startsWith('Use tide')),
    );
  await pastCode();
  await use();
  expect(show).not.toHaveBeenCalled();
  expect(document.body.textContent).toContain('The bots could not be paused');
  ok = true;
  await use();
  expect(show).toHaveBeenCalledWith('tide');
});

test('without a signed-in agent, going over ends at the agents and not at an empty screen', async () => {
  let used = false;
  const { text, show } = await open({
    'machines setup': () =>
      envelope({ ...setup, steps: setup.steps.filter(({ id }) => id !== 'claude') }),
    'machines moves': () => envelope([moved({ used })]),
    'machines moves use': () => {
      used = true;
      return envelope({ machine: 'tide', bots: [], automations: [], failed: [] });
    },
  });
  await pastCode();
  await click(
    [...document.querySelectorAll('button')].find((b) => b.textContent?.startsWith('Use tide')),
  );
  expect(show).not.toHaveBeenCalled();
  expect(text()).toContain('Sign in to an agent, and your sessions can go on.');
  expect(button('Copy everything')).toBeUndefined();
});

test('undo asks first, and says what stays there', async () => {
  const { text, sent } = await open(
    {
      'machines moves': () => envelope([moved()]),
      'machines moves undo': () =>
        envelope({
          move: 'm1',
          removed: 3,
          stays: [{ key: 'project:reef', title: 'reef', why: 'new.txt is new there' }],
          paused: { bots: ['scout'], automations: [] },
        }),
    },
    { view: 'undo', name: 'tide' },
  );
  expect(sent('undo')).toEqual([]);
  await click(button('Remove the copy'));
  expect(text()).toContain('Not everything was removed');
  expect(text()).toContain('New.txt is new there');
  expect(text()).toContain('Still paused on this Mac: scout.');
});

test('an undo that was cut off is done again before anything else', async () => {
  const { text, sent } = await open({
    'machines moves': () => envelope([moved({ undoing: true })]),
    'machines moves undo': () => failure('tide does not answer'),
  });
  expect(text()).toContain('Undoing the copy to tide stopped');
  expect(text()).not.toContain('Use tide');
  await click(button('Undo the copy'));
  await click(button('Remove the copy'));
  expect(sent('undo')).toHaveLength(1);
  expect(text()).toContain('tide does not answer');
});

test('a copy that could not be looked up is not taken for none', async () => {
  let there = false;
  const { text } = await open({
    'machines moves': () => {
      if (!there) throw new Error('no envelope');
      return envelope([moved()]);
    },
  });
  expect(text()).toContain('Mesa on this Mac did not answer.');
  expect(button('Copy everything')).toBeUndefined();
  there = true;
  await click(button('Check again'));
  await pastCode();
  expect(text()).toContain('tide has your work');
});

test('two things that are asked about never share a tick', () => {
  const keys = ['file:my app/.env', 'file:my_app/.env', 'file:my-app/.env', 'file:my_20_app/.env'];
  expect(new Set(keys.map(idOf)).size).toBe(keys.length);
});

test('a check that was stopped copies nothing when it ends', async () => {
  let end = () => {};
  const { text, sent } = await open({
    'machines move': () =>
      new Promise((resolve) => {
        end = () => resolve(envelope({ ...plan, asks: [] }));
      }),
  });
  await click(button('Copy everything'));
  await click(button('Stop'));
  await act(async () => end());
  expect(sent('--yes')).toEqual([]);
  expect(text()).toContain('Bring your work');
});
