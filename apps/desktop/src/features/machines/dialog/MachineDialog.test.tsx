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
  failure,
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
  ...over,
});
const setupOf = (...steps: SetupStep[]): MachineSetup => ({
  name: 'tide',
  terminal: 'ssh -t tide-pool',
  left: steps.filter((each) => each.state !== 'done').length,
  steps,
});

async function open(first: MachineView, answers: Parameters<typeof fakeBridge>[0] = {}) {
  const mac = fakeBridge(answers);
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
const next = () => click(button('Next'));

test('the guide puts what a person typed in each command, as nothing a shell reads', async () => {
  const { text } = await open({ view: 'guide' });
  expect(text()).not.toMatch(/recommended|not tried/i);
  await next();
  expect(text()).toContain('on 2026-12-23');
  await fill('guide-name', 'Tide-Box; rm $(x)');
  await fill('guide-project', '-lantern`cove`"');
  await next();
  await next();
  expect(text()).toContain('compute firewall-rules delete default-allow-ssh');
  expect(text()).toContain('--project=lanterncove');
  await next();
  expect(text()).toContain('instances create tide-boxrmx --project=lanterncove');
  // Only the name is kept.
  const kept = Object.values({ ...localStorage }).join();
  expect(kept).toContain('tide-boxrmx');
  expect(kept).not.toContain('lanterncove');
});

test('every cloud closes the network before the machine is made, and ends with how to delete it', async () => {
  const { CLOUDS } = await import('../guide/clouds');
  for (const cloud of CLOUDS) {
    if (cloud.id === 'own') continue;
    const names = cloud.parts.map((part) => part.short);
    expect(names.indexOf('Network')).toBeLessThan(names.indexOf('Machine'));
    expect(names.at(-1)).toBe('Connect');
    expect(cloud.cost?.title).toMatch(/2026-12-23/);
    expect(cloud.remove?.at(-1)?.title).toBe('See that nothing is left that costs');
  }
});

test('a machine is added by the guide once it answers', async () => {
  localStorage.setItem('mesa.machineGuide', JSON.stringify({ cloud: 'own', at: 3, name: 'tide' }));
  let reached = false;
  const { mac, text } = await open(
    { view: 'guide' },
    {
      'machines test': () =>
        envelope({ ok: false, step: reached ? 'mesa' : 'ssh', message: 'SSH does not answer.' }),
      'machines add': () => envelope({ name: 'tide', alias: 'tide', profile: 'default' }),
      'machines setup': () => envelope(setupOf(step('mesa'))),
    },
  );
  // The address was not kept, so it is asked for before the page that was left.
  expect(text()).toContain('A few details');
  await fill('guide-ip', '203.0.113.10');
  await next();
  expect(text()).toContain('HostName 203.0.113.10');
  await click(button('Check the connection'));
  expect(text()).toContain('SSH does not answer.');
  expect(button('Add tide')?.disabled).toBe(true);
  reached = true;
  await click(button('Check the connection'));
  await click(button('Add tide'));
  expect(mac.calls).toContainEqual(['--json', 'machines', 'test', '--new', '--', 'tide']);
  expect(text()).toContain('Set up tide');
  expect(localStorage.getItem('mesa.machineGuide')).toBeNull();
});

test('a step is done when the machine shows it, and can be left out', async () => {
  let done = false;
  const { mac, text } = await open(
    { view: 'setup', name: 'tide' },
    {
      'machines setup': () =>
        envelope(
          setupOf(
            step('stay', {
              state: done ? 'done' : 'todo',
              commands: ['sudo loginctl'],
              canSkip: false,
            }),
            step('phone', { commands: ['mesa phone pair'] }),
          ),
        ),
    },
  );
  expect(text()).toContain('ssh -t tide-pool');
  await click(button('Check'));
  expect(text()).not.toContain('On');
  done = true;
  await click(button('Check'));
  expect(text()).toContain('mesa phone pair');
  await click(button('Skip'));
  expect(mac.calls.at(-1)).toEqual(['--json', 'machines', 'setup', '--skip=phone', '--', 'tide']);
});

test('this Mac is copied from only after a yes', async () => {
  const { mac, text } = await open(
    { view: 'setup', name: 'tide' },
    {
      'machines setup': () => envelope(setupOf(step('vault', { canSkip: false }))),
      'machines vault send': () => failure('tide has a vault already'),
    },
  );
  const sent = () => mac.calls.filter((call) => call.includes('send'));
  await click(button("Copy this Mac's"));
  expect(sent()).toEqual([]);
  await click(button('Copy my vault'));
  expect(sent()).toHaveLength(1);
  expect(text()).toContain('tide has a vault already');
});

test('an agent signs in with the code of its page, which is on no screen and in no call', async () => {
  const { mac, machines, written, text, say, follows } = await open(
    { view: 'setup', name: 'tide' },
    {
      'machines setup': () =>
        envelope(setupOf(step('claude', { commands: ['claude auth login'] }))),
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
    { view: 'setup', name: 'tide' },
    { 'machines setup': () => envelope(setupOf(step('codex'))) },
  );
  await click(button('Sign in'));
  await say({ type: 'page', url: 'https://auth.openai.com/x', code: 'AB12-CD34' });
  expect(text()).toContain('Type this code there: AB12-CD34');
  const before = mac.calls.length;
  await say({ type: 'end', ok: true, reason: null });
  expect(mac.calls.slice(before)).toContainEqual(['--json', 'machines', 'setup', '--', 'tide']);
  // The machine still does not show it: no spinner without an end.
  expect(text()).toContain('does not show it as signed in yet');
  expect(button('Try again')).toBeTruthy();
});
