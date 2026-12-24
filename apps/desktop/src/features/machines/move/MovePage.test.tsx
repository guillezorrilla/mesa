// @vitest-environment happy-dom
import type { MachineMove, MachineMovePlan, MachineSetup } from '@mesa/core';
import { beforeEach, expect, test, vi } from 'vitest';
import { createClient } from '@/lib/client';
import { PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import { button, click, envelope, failure, fakeBridge, renderWithMesa } from '@/lib/testing';
import { MachineDialog } from '../dialog/MachineDialog';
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
const setup: MachineSetup = {
  name: 'tide',
  terminal: 'ssh -t tide-pool',
  left: 1,
  steps: [
    { ...agent('claude', 'Mesa', 'done'), id: 'mesa' },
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

async function open(answers: Parameters<typeof fakeBridge>[0]) {
  const mac = fakeBridge({
    'machines setup': () => envelope(setup),
    'machines list': () => envelope({ machines: [], version: '0.0.1' }),
    projects: () =>
      envelope([
        { name: 'reef', path: '/src/reef' },
        { name: 'cove', path: '/src/cove' },
      ]),
    ...answers,
  });
  const show = vi.fn();
  const place = { ...THIS_MAC, mac: createClient(mac.bridge), show };
  const byTestId = await renderWithMesa(
    <PlaceContext value={place}>
      <MachineDialog view={{ view: 'move', name: 'tide' }} onView={() => {}} onClose={() => {}} />
    </PlaceContext>,
    mac.bridge,
  );
  const text = () => byTestId('machine-dialog')[0]?.textContent ?? '';
  const sent = (word: string) => mac.calls.filter((call) => call.includes(word));
  return { mac, text, show, sent };
}

test('it copies what was chosen and ticked, after the check said what goes and what stays', async () => {
  let all: MachineMove[] = [];
  const { text, sent } = await open({
    'machines moves': () => envelope(all),
    'machines move': (args) => {
      if (args.includes('--yes')) all = [moved()];
      return envelope(plan);
    },
  });
  expect(text()).toContain('Antigravity');
  await click(button('Next'));
  await click(document.getElementById(idOf('project:cove')) ?? undefined);
  await click(document.getElementById('move-part-settings') ?? undefined);
  await click(button('Check what goes'));
  expect(text()).toContain('Ready to copy to tide');
  expect(text()).toContain('A GitHub token is in its chat.');
  expect(text()).toContain(
    'It has not ended. Stop it, or dismiss it if its terminal is gone, then copy again.',
  );
  expect(text()).toContain('Nothing there is written over.');
  expect(sent('--yes')).toEqual([]);
  await click(document.getElementById(idOf('file:reef/.env')) ?? undefined);
  await click(button('Copy to tide'));
  expect(sent('--yes')).toEqual([
    [
      '--json',
      'machines',
      'move',
      '--only=reef',
      '--without=settings',
      '--take=file:reef/.env',
      '--yes',
      '--',
      'tide',
    ],
  ]);
  expect(text()).toContain('tide has it all');
  expect(text()).toContain('Sign in to Antigravity');
  expect(text()).toContain('Connect Codex');
});

test('a copy that was cut off goes on with the same choice', async () => {
  let state: MachineMove['state'] = 'copying';
  const { text, sent } = await open({
    'machines moves': () => envelope([moved({ state, without: ['vault'] })]),
    'machines move': () => {
      state = 'copied';
      return envelope(plan);
    },
  });
  expect(text()).toContain('The copy to tide stopped');
  await click(button('Go on'));
  expect(sent('--yes')[0]).toEqual(expect.arrayContaining(['--only=reef', '--without=vault']));
  expect(text()).toContain('tide has it all');
});

test('a copy that runs shows how far it is', async () => {
  const progress = { at: 'project:reef', done: 1_000_000, all: 2_000_000 };
  const { text } = await open({
    'machines moves': () => envelope([moved({ state: 'copying', progress })]),
  });
  expect(text()).toContain('1.0 MB of 2.0 MB');
  expect(text()).toContain('Vaultcopied');
  expect(text()).toContain('Project reefcopying');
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
  await click(button('Use tide'));
  expect(show).not.toHaveBeenCalled();
  expect(document.body.textContent).toContain('The bots could not be paused');
  ok = true;
  await click(button('Use tide'));
  expect(show).toHaveBeenCalledWith('tide');
});

test('undo asks first, and says what stays there', async () => {
  const { text, sent } = await open({
    'machines moves': () => envelope([moved()]),
    'machines moves undo': () =>
      envelope({
        move: 'm1',
        removed: 3,
        stays: [{ key: 'project:reef', title: 'reef', why: 'new.txt is new there' }],
        paused: { bots: ['scout'], automations: [] },
      }),
  });
  await click(button('Undo the copy'));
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
  expect(button('Use tide')).toBeUndefined();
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
  expect(text()).not.toContain('First sign in');
  there = true;
  await click(button('Check again'));
  expect(text()).toContain('tide has it all');
});

test('two things that are asked about never share a tick', () => {
  const keys = ['file:my app/.env', 'file:my_app/.env', 'file:my-app/.env', 'file:my_20_app/.env'];
  expect(new Set(keys.map(idOf)).size).toBe(keys.length);
});
