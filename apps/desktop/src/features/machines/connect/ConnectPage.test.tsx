// @vitest-environment happy-dom
import type { MachineConnect } from '@mesa/core';
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { createClient } from '@/lib/client';
import { PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import {
  button,
  click,
  envelope,
  failure,
  fakeBridge,
  fakeMachines,
  fakePlatform,
  fakeTerminals,
  fill,
  renderWithMesa,
} from '@/lib/testing';
import { MachineDialog, type MachineView } from '../dialog/MachineDialog';

const TO = 'otter@203.0.113.10';
const stand = (over: Partial<MachineConnect>): MachineConnect => ({
  name: 'my-machine',
  to: TO,
  at: 'done',
  message: '',
  ...over,
});
const TRUST = stand({
  at: 'trust',
  needs: 'yes',
  fingerprint: 'SHA256:tide',
  message: 'Compare it:',
});
const PASSWORD = stand({ at: 'sign-in', needs: 'password', message: 'Your password there' });
const INSTALL = stand({
  at: 'install',
  needs: 'install',
  command: 'curl x | sh',
  message: 'A yes.',
});

/** The dialog over a Mesa that says `stands` one after the other, the last one from then on. */
async function open(first: MachineView, ...stands: (MachineConnect | string)[]) {
  const given: (string | undefined)[] = [];
  const mac = fakeBridge({
    'machines hosts': () => envelope(['tide-pool', 'north-pier']),
    'machines connect': (_, stdin) => {
      given.push(stdin);
      const now = stands.length > 1 ? stands.shift() : stands[0];
      return typeof now === 'string' ? failure(now) : envelope(now);
    },
    'machines setup': () => envelope({ name: 'my-machine', terminal: '', left: 0, steps: [] }),
    'machines moves': () => envelope([]),
    projects: () => envelope([]),
  });
  const machines = fakeMachines();
  const terms = fakeTerminals();
  const place = {
    ...THIS_MAC,
    mac: createClient(mac.bridge),
    known: { machines: [{ name: 'pier', alias: 'north-pier', profile: 'default' }], version: '1' },
  };
  function Opened() {
    const [view, setView] = useState(first);
    return (
      <PlaceContext value={place}>
        <MachineDialog view={view} onView={setView} onClose={() => {}} />
      </PlaceContext>
    );
  }
  const byTestId = await renderWithMesa(
    <Opened />,
    mac.bridge,
    fakePlatform({ machines: machines.host, terminal: terms.host }),
  );
  const text = () => byTestId('machine-dialog')[0]?.textContent ?? '';
  const sent = () => mac.calls.filter((call) => call.includes('connect')).map((c) => c.slice(3));
  return { byTestId, mac, machines, terms, text, sent, given };
}
const password = () => document.querySelector<HTMLInputElement>('input[type="password"]');

test('one field takes an address, and the free names of the SSH config are one press', async () => {
  const { text, sent } = await open({ view: 'start' }, 'no such address');
  expect(text()).toContain('tide-pool');
  // It is a machine already.
  expect(text()).not.toContain('north-pier');
  for (const cloud of ['Google Cloud', 'Amazon Web Services', 'Microsoft Azure'])
    expect(text()).toContain(cloud);
  expect(text()).not.toContain('Hetzner');
  expect(text()).not.toMatch(/USD|EUR/);
  await click(button('Connect'));
  expect(text()).toContain('Write the address first');
  expect(sent()).toEqual([]);
  await fill('machine-to', ` ssh -p 2222 ${TO} `);
  await click(button('Connect'));
  expect(sent()).toEqual([['--', `ssh -p 2222 ${TO}`]]);
  // What Mesa cannot start on is said, and the way back is there.
  expect(text()).toContain('no such address');
  await click(document.querySelector<HTMLElement>('[aria-label="Back"]') ?? undefined);
  expect(text()).toContain('Connect to one you have');
});

test('a new machine waits for a yes, then for the password, which is in no argument and not kept', async () => {
  const wrong = { ...PASSWORD, why: 'wrong-password', message: 'That password was not taken.' };
  const { text, sent, given, mac } = await open(
    { view: 'connect', to: TO },
    TRUST,
    PASSWORD,
    wrong,
    stand({}),
  );
  expect(text()).toContain('SHA256:tide');
  expect(password()).toBeNull();
  await click(button('Trust and go on'));
  await fill(password()?.id ?? '', 'low tide');
  await click(button('Sign in'));
  expect(text()).toContain('That password was not taken.');
  expect(password()?.value).toBe('');
  await fill(password()?.id ?? '', 'high tide');
  await click(button('Sign in'));
  expect(sent()).toEqual([
    ['--', TO],
    ['--trust=SHA256:tide', '--', TO],
    ['--trust=SHA256:tide', '--password', '--', TO],
    ['--trust=SHA256:tide', '--password', '--', TO],
  ]);
  expect(given.slice(2)).toEqual(['low tide\n', 'high tide\n']);
  expect(JSON.stringify([mac.calls, { ...localStorage }])).not.toContain(' tide"');
  expect(text()).toContain('my-machine is connected');
});

test('a key that changed is refused with no field for a password, and the next yes is a new one', async () => {
  const changed = stand({ at: 'trust', why: 'changed', message: 'Another computer may answer.' });
  const { text, sent } = await open({ view: 'connect', to: TO }, TRUST, changed, TRUST);
  await click(button('Trust and go on'));
  expect(text()).toContain('Another computer may answer.');
  expect(password()).toBeNull();
  await click(button('Try again'));
  expect(sent().at(-1)).toEqual(['--', TO]);
  expect(button('Trust and go on')).toBeTruthy();
});

test('each failure is said at its step, and Try again goes on from there', async () => {
  const fails: [MachineConnect['at'], string, string][] = [
    ['reach', 'no-answer', 'It does not answer.'],
    ['reach', 'refused', 'Nothing listens there.'],
    ['install', 'too-old', 'It runs Ubuntu 18.04.'],
    ['install', 'no-room', 'It has no room.'],
  ];
  const { text, sent } = await open(
    { view: 'connect', to: 'tide-pool' },
    ...fails.map(([at, why, message]) => stand({ to: 'tide-pool', at, why, message })),
  );
  for (const [index, [at, , message]] of fails.entries()) {
    const step = [...document.querySelectorAll('li')].find((li) =>
      li.querySelector('[role="alert"]'),
    );
    expect(step?.textContent).toContain(at === 'reach' ? 'Reach tide-pool' : 'Install Mesa');
    expect(text()).toContain(message);
    expect(sent()).toHaveLength(index + 1);
    if (index < fails.length - 1) await click(button('Try again'));
  }
});

test('the install shows its command and runs in the window after a press, up to one that ends well', async () => {
  const { text, machines, terms, sent, byTestId } = await open(
    { view: 'connect', to: TO },
    INSTALL,
    INSTALL,
    stand({}),
  );
  expect(text()).toContain('curl x | sh');
  expect(machines.calls).toEqual([]);
  await click(button('Run it'));
  // The page names the machine, never the command.
  expect(machines.calls).toEqual(['install on my-machine']);
  expect(byTestId('machine-terminal')).toHaveLength(1);
  expect(button('Run it')).toBeUndefined();
  await act(async () => terms.exit('install'));
  expect(text()).toContain('It did not finish');
  await click(button('Try again'));
  await act(async () => terms.exit('install'));
  expect(sent()).toHaveLength(3);
  expect(text()).toContain('my-machine is connected');
});

test('what breaks while Mesa waits for the password is said, and Try again asks for it again', async () => {
  const { text } = await open(
    { view: 'connect', to: TO },
    PASSWORD,
    'the Keychain is locked',
    PASSWORD,
  );
  await fill(password()?.id ?? '', 'low tide');
  await click(button('Sign in'));
  expect(text()).toContain('the Keychain is locked');
  expect(password()).toBeNull();
  await click(button('Try again'));
  expect(password()).toBeTruthy();
});
