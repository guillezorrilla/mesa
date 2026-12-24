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
  needed: id !== 'phone' && !['done', 'skipped'].includes(over.state ?? 'todo'),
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
  // It costs money, so how long it runs is chosen before there is a command to paste.
  expect(text()).not.toContain('instances create');
  const pick = (id: string) =>
    click(document.querySelector<HTMLElement>(`[data-testid="choice-${id}"]`) ?? undefined);
  await pick('kept');
  expect(text()).toContain('instances create tide-boxrmx --project=lanterncove');
  expect(text()).not.toContain('--max-run-duration');
  await pick('limited');
  expect(text()).toMatch(
    /--no-scopes \\\n {2}--max-run-duration=12h --instance-termination-action=DELETE/,
  );
});

test('the guide opens again where it was left, with all but the address', async () => {
  localStorage.setItem(
    'mesa.machineGuide',
    JSON.stringify({ cloud: 'google', at: 3, name: 'tide', project: 'lantern-cove; ls' }),
  );
  const { text } = await open({ view: 'guide' });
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
  expect(text()).toContain('Mesa does not keep the address');
  await fill('guide-ip', '203.0.113.10');
  await next();
  expect(text()).toContain('HostName 203.0.113.10');
  expect(JSON.stringify({ ...localStorage })).not.toContain('203.0.113.10');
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

test('a step is done when the machine shows it, can be left out, and the phone is not waited for', async () => {
  let done = false;
  let out = false;
  const { byTestId, mac, text } = await open(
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
            step('project', { state: out ? 'skipped' : 'todo' }),
            step('phone', { commands: ['mesa phone pair'] }),
          ),
        ),
    },
  );
  const header = (at: number) =>
    byTestId('step-section')[at]?.querySelector('button')?.textContent ?? '';
  // One line to paste, with no terminal to open on the machine first.
  expect(text()).toContain("ssh -t tide-pool 'sudo loginctl'");
  expect(text()).toContain('Is that window still signed in to tide? Type exit there first');
  await click(button('I ran it, check now'));
  expect(header(0)).not.toContain('done');
  done = true;
  await click(button('I ran it, check now'));
  expect(header(0)).toContain('done');
  expect(text()).toContain("ssh -t tide-pool 'mesa phone pair'");
  expect(button('Later')).toBeTruthy();
  out = true;
  await click(button('Skip'));
  expect(mac.calls.at(-1)).toEqual(['--json', 'machines', 'setup', '--skip=project', '--', 'tide']);
  expect(text()).toContain('tide is ready');
  expect(text()).toContain("ssh -t tide-pool 'mesa phone pair'");
  expect(button('Done')).toBeTruthy();
});

test('one press makes the vault, turns on the restart and copies the notes, each shown as it goes', async () => {
  const did = new Set<string>();
  let answer = () => {};
  const held = new Promise<void>((go) => (answer = go));
  const does = (id: string) => async () => {
    if (id === 'restart') await held;
    did.add(id);
    return envelope({});
  };
  const state = (id: string, needs?: string) =>
    did.has(id) ? 'done' : needs && !did.has(needs) ? 'waits' : 'todo';
  const { byTestId, mac, text } = await open(
    { view: 'setup', name: 'tide' },
    {
      'machines setup': () =>
        envelope(
          setupOf(
            step('vault', { state: state('vault'), canSkip: false }),
            step('restart', { state: state('restart', 'vault') }),
            step('copy', { state: state('copy', 'vault') }),
            step('claude'),
          ),
        ),
      'machines vault new': does('vault'),
      '--machine=tide automations install': does('restart'),
      'machines vault sync': does('copy'),
    },
  );
  await click(button('Set up'));
  expect(did).toEqual(new Set(['vault']));
  expect(text()).toContain('Turning it on');
  expect(button('Set up')).toBeUndefined();
  await act(async () => answer());
  expect(mac.calls.filter((call) => call.includes('send'))).toEqual([]);
  expect([...did]).toEqual(['vault', 'restart', 'copy']);
  // The next part opens by itself.
  const open2 = document.querySelector('button[aria-expanded="true"]');
  expect(open2?.textContent).toContain('Sign in to an agent');
  expect(byTestId('step-section')[0]?.querySelector('button')?.textContent).toContain('done');
});

test('this Mac is copied from only after it was picked, and a failure stops there', async () => {
  const { mac, text } = await open(
    { view: 'setup', name: 'tide' },
    {
      'machines setup': () =>
        envelope(setupOf(step('vault', { canSkip: false }), step('restart', { state: 'waits' }))),
      'machines vault send': () => failure('tide has a vault already'),
    },
  );
  const sent = () => mac.calls.filter((call) => call.includes('send'));
  await click(document.querySelector<HTMLElement>('[data-testid="choice-send"]') ?? undefined);
  expect(text()).toContain('Every note of your vault is copied to tide');
  expect(sent()).toEqual([]);
  await click(button('Copy my vault and set up'));
  expect(sent()).toHaveLength(1);
  expect(mac.calls.some((call) => call.includes('automations'))).toBe(false);
  expect(text()).toContain('tide has a vault already');
  expect(button('Try again')).toBeTruthy();
});

test('one signed-in agent is enough, and nothing has to be skipped', async () => {
  const { text } = await open(
    { view: 'setup', name: 'tide' },
    {
      'machines setup': () =>
        envelope(
          setupOf(
            step('claude', { state: 'done' }),
            step('codex', { needed: false }),
            step('project'),
          ),
        ),
    },
  );
  expect(text()).toContain('1 of 2 parts done');
  expect(document.querySelector('button[aria-expanded="true"]')?.textContent).toContain(
    'Start working',
  );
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
