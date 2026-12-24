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
const next = () => click(button('Next'));

test('the guide puts what a person typed in each command, as nothing a shell reads', async () => {
  const { text } = await open({ view: 'guide', cloud: 'google' });
  // What it costs is said without a price, as those change.
  expect(text()).toContain('It costs money every hour until you delete it');
  expect(text()).not.toMatch(/USD|EUR|recommended|12 hours/i);
  await fill('guide-name', 'Tide-Box; rm $(x)');
  await fill('guide-project', '-lantern`cove`"');
  await next();
  await next();
  expect(text()).toContain('compute firewall-rules delete default-allow-ssh');
  expect(text()).toContain('--project=lanterncove');
  await next();
  expect(text()).toContain('instances create tide-boxrmx --project=lanterncove');
  expect(text()).not.toContain('--max-run-duration');
});

test('the guide opens again where it was left, with all but the address', async () => {
  localStorage.setItem(
    'mesa.machineGuide',
    JSON.stringify({ cloud: 'google', at: 3, name: 'tide', project: 'lantern-cove; ls' }),
  );
  const { text } = await open({ view: 'guide', cloud: 'google' });
  expect(text()).toContain('--project=lantern-covels');
  await click(button('Next'));
  expect(JSON.parse(localStorage.getItem('mesa.machineGuide') ?? '')).toEqual({
    cloud: 'google',
    at: 4,
    name: 'tide',
    project: 'lantern-covels',
    zone: 'us-central1-a',
    user: 'mesa',
  });
});

test('every cloud closes the network before the machine is made, and ends with how to delete it', async () => {
  const { CLOUDS } = await import('../guide/clouds');
  for (const cloud of CLOUDS) {
    const names = cloud.parts.map((part) => part.short);
    expect(names.indexOf('Network')).toBeLessThan(names.indexOf('Machine'));
    expect(names.at(-1)).toBe('Connect');
    expect(JSON.stringify(cloud)).not.toMatch(/USD|EUR|max-run-duration/);
    expect(cloud.remove?.at(-1)?.title).toBe('See that nothing is left that costs');
  }
});

test('the guide ends by connecting the name it made, and is forgotten once that works', async () => {
  localStorage.setItem(
    'mesa.machineGuide',
    JSON.stringify({ cloud: 'hetzner', at: 6, name: 'tide' }),
  );
  let works = false;
  const { mac, text } = await open(
    { view: 'guide', cloud: 'hetzner' },
    {
      'machines connect': () =>
        envelope(
          works
            ? { name: 'tide', to: 'tide', at: 'done', message: '' }
            : { name: 'tide', to: 'tide', at: 'reach', why: 'no-answer', message: 'No answer.' },
        ),
      'machines setup': () => envelope(setupOf(step('claude'))),
      'machines moves': () => envelope([]),
    },
  );
  await click(button('Connect'));
  expect(mac.calls).toContainEqual(['--json', 'machines', 'connect', '--', 'tide']);
  expect(text()).toContain('No answer.');
  expect(localStorage.getItem('mesa.machineGuide')).not.toBeNull();
  works = true;
  await click(button('Try again'));
  expect(text()).toContain('tide is connected');
  expect(localStorage.getItem('mesa.machineGuide')).toBeNull();
});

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
  expect(text()).toContain('Type this code there: AB12-CD34');
  const before = mac.calls.length;
  await say({ type: 'end', ok: true, reason: null });
  expect(mac.calls.slice(before)).toContainEqual(['--json', 'machines', 'setup', '--', 'tide']);
  // The machine still does not show it: no spinner without an end.
  expect(text()).toContain('does not show it as signed in yet');
  expect(button('Try again')).toBeTruthy();
});
