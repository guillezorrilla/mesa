// @vitest-environment happy-dom
import type { MachineSetup, SetupStep } from '@mesa/core';
import { act, useState } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { createClient } from '@/lib/client';
import { PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import {
  button,
  click,
  envelope,
  fakeBridge,
  fakeFollows,
  fakeMachines,
  fakePlatform,
  fill,
  renderWithMesa,
} from '@/lib/testing';
import { MachineDialog, type MachineView } from './MachineDialog';

beforeEach(() => localStorage.clear());

const step = (id: SetupStep['id'], over: Partial<SetupStep> = {}): SetupStep => ({
  id,
  title: `The ${id}`,
  state: 'todo',
  line: `About the ${id}.`,
  commands: [],
  canSkip: true,
  needed: id !== 'phone' && !['done', 'skipped'].includes(over.state ?? 'todo'),
  ...over,
});
const setupOf = (...steps: SetupStep[]): MachineSetup => ({
  name: 'tide',
  terminal: 'ssh -t tide-pool',
  left: steps.filter((each) => each.state !== 'done').length,
  steps,
});

/** Mesa is there, with all it needs. */
const READY = (['mesa', 'tools', 'stay'] as const).map((id) => step(id, { state: 'done' }));

async function open(first: MachineView, answers: Parameters<typeof fakeBridge>[0] = {}) {
  const mac = fakeBridge({
    'machines moves': () => envelope([]),
    projects: () => envelope([]),
    ...answers,
  });
  const machines = fakeMachines();
  const follows = fakeFollows();
  const written: string[] = [];
  follows.host.write = async (_, line) => void written.push(line);
  const platform = fakePlatform({ machines: machines.host, follow: follows.host });
  const place = { ...THIS_MAC, mac: createClient(mac.bridge) };
  function Opened() {
    const [view, setView] = useState(first);
    return (
      <PlaceContext value={place}>
        <MachineDialog view={view} onView={setView} onClose={() => {}} />
      </PlaceContext>
    );
  }
  const byTestId = await renderWithMesa(<Opened />, mac.bridge, platform);
  const text = () => byTestId('machine-dialog')[0]?.textContent ?? '';
  const say = (line: object) => act(async () => follows.push(line));
  return { byTestId, mac, machines, follows, written, text, say, platform };
}

test('an agent signs in with the code of its page, which is on no screen and in no call', async () => {
  const { mac, machines, written, text, say, follows } = await open(
    { view: 'work', name: 'tide' },
    {
      'machines setup': () =>
        envelope(setupOf(...READY, step('claude', { commands: ['claude auth login'] }))),
    },
  );
  await click(button('Sign in'));
  expect(machines.calls).toEqual(['sign in claude on tide']);
  await say({ type: 'installing' });
  expect(text()).toContain('Installing it first');
  await say({ type: 'page', url: 'https://claude.ai/x', code: null });
  const field = document.querySelector<HTMLInputElement>('input[type="password"]');
  await fill(field?.id ?? '', 'secret#code');
  await click(button('Continue'));
  expect(written).toEqual(['{"code":"secret#code"}']);
  await say({ type: 'again' });
  expect(text()).toContain('That code was not taken');
  expect(document.querySelector<HTMLInputElement>('input[type="password"]')?.value).toBe('');
  expect(JSON.stringify([mac.calls, { ...localStorage }])).not.toContain('secret');
  await say({ type: 'end', ok: false, reason: 'timed-out' });
  expect(text()).toContain('claude auth login');
  expect(follows.calls.at(-1)).toEqual(['close', 'sign-in']);
});

test('an agent whose page asks for a code shows it, and its end reads the machine again', async () => {
  const { mac, text, say } = await open(
    { view: 'work', name: 'tide' },
    { 'machines setup': () => envelope(setupOf(...READY, step('codex'))) },
  );
  await click(button('Sign in'));
  await say({ type: 'page', url: 'https://auth.openai.com/x', code: 'AB12-CD34' });
  expect(text()).toContain('Type this code there:AB12-CD34');
  const before = mac.calls.length;
  await say({ type: 'end', ok: true, reason: null });
  expect(mac.calls.slice(before)).toContainEqual(['--json', 'machines', 'setup', '--', 'tide']);
  // The machine still does not show it: no spinner without an end.
  expect(text()).toContain('does not show it as signed in yet');
  expect(button('Try again')).toBeTruthy();
});
