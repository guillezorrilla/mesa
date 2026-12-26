// @vitest-environment happy-dom
import type { CloudDeleted, CloudStand, Machine } from '@mesa/core';
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { createClient } from '@/lib/client';
import { PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import { button, click, deferred, envelope, fakeBridge, fill, renderWithMesa } from '@/lib/testing';
import { MachineDialog, type MachineView } from '../dialog/MachineDialog';
import { MachinesSettingsPanel } from '../MachinesSettingsPanel';

const BILLING = { label: 'Open Google Billing', url: 'https://console.cloud.google.com/billing' };
const SIGN_IN: CloudStand = { at: 'sign-in', message: 'Sign in with the account that pays.' };
const NO_BILLING: CloudStand = {
  at: 'billing',
  why: 'no-billing',
  message: 'This account has no active billing account.',
  link: BILLING,
};
const CHOOSE: CloudStand = {
  at: 'choose',
  message: 'Choose',
  account: 'otter@tide.example',
  name: 'my-machine',
  places: [
    { zone: 'us-central1-a', name: 'Iowa' },
    { zone: 'europe-west3-a', name: 'Frankfurt' },
  ],
  billing: [{ id: '0A-1', name: 'Reef' }],
  projects: [{ id: 'reef-1', name: 'Reef' }],
};
const part = (at: CloudStand['at'], over: Partial<CloudStand> = {}): CloudStand => ({
  at,
  message: `At ${at}`,
  name: 'harbor-box',
  ...over,
});
const GONE: CloudDeleted = { name: 'harbor-box', state: 'gone', message: 'It is gone at Google.' };
const MADE: Machine = {
  name: 'harbor-box',
  address: 'mesa@harbor-box.reef-1',
  profile: 'default',
  cloud: { id: 'google', account: 'otter@tide.example', project: 'reef-1', zone: 'us-central1-a' },
};

/** `stands` are the answers to each `machines create`, `deletes` to each `machines delete`. */
async function open(
  what: MachineView | Machine,
  stands: (CloudStand | Promise<unknown>)[],
  deletes = [GONE],
) {
  const next = <T,>(of: T[]) => {
    const said = of.shift();
    if (!said) throw new Error('one call too many');
    return said instanceof Promise ? said : envelope(said);
  };
  const mac = fakeBridge({
    'machines create': () => next(stands),
    'machines delete': () => next(deletes),
    'machines remove': () =>
      envelope({ ...MADE, link: { label: 'Open it at Google', url: 'https://x' } }),
    'machines setup': () => envelope({ name: 'harbor-box', terminal: '', left: 0, steps: [] }),
    'machines moves': () => envelope([]),
    'machines hosts': () => envelope([]),
    projects: () => envelope([]),
  });
  const known = { machines: 'view' in what ? [] : [what], version: '1.0.0' };
  const place = { ...THIS_MAC, mac: createClient(mac.bridge), known };
  const views: string[] = [];
  function Opened({ first }: { first: MachineView }) {
    const [view, setView] = useState<MachineView | undefined>(first);
    const onView = (next: MachineView) => {
      views.push(next.view);
      setView(next);
    };
    return view && <MachineDialog view={view} onView={onView} onClose={() => setView(undefined)} />;
  }
  await renderWithMesa(
    <PlaceContext value={place}>
      {'view' in what ? <Opened first={what} /> : <MachinesSettingsPanel onOpen={() => {}} />}
    </PlaceContext>,
    mac.bridge,
  );
  const calls = (verb: string) =>
    mac.calls.filter((call) => call[2] === verb).map((call) => call.slice(3).join(' '));
  return { calls, views, text: () => document.body.textContent ?? '' };
}

test('three steps, with a way to pay in between, and nothing is made before Create', async () => {
  const { calls, text } = await open({ view: 'cloud', cloud: 'google' }, [
    SIGN_IN,
    NO_BILLING,
    NO_BILLING,
    CHOOSE,
    part('network'),
    part('create'),
    part('connect'),
    part('install'),
    part('done'),
  ]);
  expect(text()).toContain('Step 1 of 3');
  await click(button('Sign in to Google'));
  expect(text()).toContain('Google needs a way to pay');
  expect(text()).toContain('Mesa never sees your card');
  expect(document.querySelector(`a[href="${BILLING.url}"]`)).toBeTruthy();
  await click(button('I added it, look again'));
  expect(text()).toContain('does not show an active one yet');
  await click(button('I added it, look again'));
  expect(text()).toContain('It costs money until you delete it');
  expect(text()).toContain('also installs Mesa');
  expect(text()).not.toMatch(/USD|EUR|12 hours/);
  expect(calls('create').join()).not.toContain('--yes');
  await fill('cloud-name', 'harbor-box');
  await click(button('Create'));
  expect(calls('create').slice(4)).toEqual([
    'google --name=harbor-box --billing=0A-1 --yes',
    ...Array(4).fill('google --name=harbor-box --yes --go-on'),
  ]);
  expect(text()).toContain('harbor-box is connected');
});

test('what Google refuses is said at its part, and goes on or is chosen again', async () => {
  const { calls, text } = await open({ view: 'cloud', cloud: 'google' }, [
    CHOOSE,
    part('network'),
    part('network', {
      why: 'billing',
      message: 'The card may need a look.',
      link: BILLING,
      machine: 'none',
    }),
    part('create'),
    part('create', { why: 'place-full', message: 'No machine is free there.', machine: 'none' }),
  ]);
  await fill('cloud-name', 'harbor-box');
  await click(button('Create'));
  expect(text()).toContain('The card may need a look.');
  await click(button('Try again'));
  expect(text()).toContain('No machine is free there.');
  await click(button('Choose again'));
  expect(calls('delete')).toEqual(['--yes --keep-sign-in -- harbor-box']);
  expect(text()).toContain('Step 2 of 3');
  expect(document.querySelector<HTMLInputElement>('#cloud-name')?.value).toBe('harbor-box');
});

test('one that was not finished goes on, asks for a yes, and is deleted by Stop', async () => {
  const { calls, text } = await open({ view: 'cloud', cloud: 'google', name: 'harbor-box' }, [
    part('connect', { needs: 'yes', fingerprint: 'SHA256:tide', message: 'Compare it.' }),
    part('install'),
    part('install', { why: 'install', message: 'The install did not finish.', machine: 'there' }),
  ]);
  await click(button('Trust and go on'));
  expect(calls('create')[1]).toBe('google --name=harbor-box --trust=SHA256:tide --yes --go-on');
  expect(text()).toContain('The install did not finish.');
  await click(button('Stop and delete it'));
  expect(calls('delete')).toEqual(['--yes -- harbor-box']);
  expect(text()).toContain('Add a machine');
});

test('deleting names what is lost, needs a second yes, and says when it may still cost', async () => {
  const lost: CloudDeleted = { name: 'harbor-box', state: 'asks', message: 'Lost: work in reef.' };
  const unsure: CloudDeleted = { ...lost, state: 'unsure', message: 'It may still cost money.' };
  const { calls, text } = await open(MADE, [], [lost, unsure, GONE]);
  expect(text()).toContain('Google Cloud, kept until you delete it');
  await click(button('Delete'));
  expect(text()).toContain('Lost: work in reef.');
  expect(calls('delete')).toEqual(['-- harbor-box']);
  await click(button('Delete the machine'));
  expect(text()).toContain('It may still cost money.');
  await click(button('Look again'));
  expect(text()).toContain('It is gone at Google.');
  expect(calls('delete').slice(1)).toEqual(['--yes -- harbor-box', '--yes -- harbor-box']);
});

test('Stop deletes what is being made, also when the window is closed after it', async () => {
  const making = deferred();
  const { calls, views, text } = await open(
    { view: 'cloud', cloud: 'google', name: 'harbor-box' },
    [part('create'), making.promise] as (CloudStand | Promise<unknown>)[],
  );
  await click(button('Stop and delete it'));
  expect(text()).toContain('then deletes what was made');
  await click(button('Close'));
  expect(calls('delete')).toEqual([]);
  await act(async () => making.resolve(envelope(part('connect'))));
  expect(calls('delete')).toEqual(['--yes -- harbor-box']);
  // It does not come back by itself.
  expect(views).toEqual([]);
});

test('after a Stop that could not delete, the button deletes again and makes nothing', async () => {
  const unsure: CloudDeleted = { ...GONE, state: 'unsure', message: 'It may still cost money.' };
  const { calls, text } = await open(
    { view: 'cloud', cloud: 'google', name: 'harbor-box' },
    [part('create', { why: 'quota', message: 'Too many.', machine: 'none' })],
    [unsure, GONE],
  );
  await click(button('Stop and delete it'));
  expect(text()).toContain('It may still cost money.');
  expect(button('Try again')).toBeUndefined();
  await click(button('Look again'));
  expect(calls('delete')).toHaveLength(2);
  expect(calls('create')).toHaveLength(1);
  expect(text()).toContain('Add a machine');
});

test('Close deletes nothing, and Mesa goes on making it', async () => {
  const making = deferred();
  const { calls, text } = await open({ view: 'cloud', cloud: 'google', name: 'harbor-box' }, [
    part('create'),
    making.promise,
    part('done'),
  ]);
  expect(text()).toContain('It goes on when you close this. Settings, Machines shows it.');
  await click(button('Close'));
  await act(async () => making.resolve(envelope(part('connect'))));
  expect(text()).not.toContain('Creating harbor-box');
  expect(calls('delete')).toEqual([]);
  expect(calls('create')).toHaveLength(3);
});

test('Amazon and Microsoft take the same steps, with no project to choose', async () => {
  for (const [cloud, name, short] of [
    ['aws', 'Amazon Web Services', 'Amazon'],
    ['azure', 'Microsoft Azure', 'Microsoft'],
  ] as const) {
    const { billing, projects: _, ...choose } = CHOOSE;
    const pays = cloud === 'azure' ? [...(billing ?? []), { id: 's-2', name: 'Tide' }] : undefined;
    const { calls, text } = await open({ view: 'start' }, [
      SIGN_IN,
      { ...choose, ...(pays && { billing: pays }) },
      part('network'),
      part('create', { why: 'signed-out', message: 'Signed out.' }),
    ]);
    const row = [...document.querySelectorAll('button')].find((b) => b.textContent?.includes(name));
    await click(row);
    await click(button(`Sign in to ${short}`));
    expect(text()).toContain(`Create a machine at ${short}`);
    expect(text()).not.toContain('Google project');
    expect(text()).toContain('checkip.amazonaws.com');
    expect(text().includes('Who pays')).toBe(cloud === 'azure');
    await click(button('Create'));
    expect(text()).toContain("Only this Mac's address may reach it.");
    expect(button(`Sign in to ${short}`)).toBeDefined();
    expect(calls('create').every((call) => call.startsWith(cloud))).toBe(true);
  }
});

test('a delete that finds no sign-in signs in first, then deletes', async () => {
  const lost: CloudDeleted = { name: 'harbor-box', state: 'asks', message: 'Lost: reef.' };
  const out: CloudDeleted = {
    ...lost,
    state: 'unsure',
    why: 'signed-out',
    message: 'Not signed in. harbor-box may still cost money.',
  };
  const aws: Machine = {
    ...MADE,
    cloud: { id: 'aws', account: '1', project: '1', zone: 'us-east-1' },
  };
  const { calls, text } = await open(aws, [SIGN_IN, CHOOSE], [lost, out, GONE]);
  await click(button('Delete'));
  await click(button('Delete the machine'));
  await click(button('Sign in to Amazon and delete'));
  // The browser was closed: nothing is deleted without a sign-in.
  expect(calls('delete')).toHaveLength(2);
  await click(button('Sign in to Amazon and delete'));
  expect(calls('create')).toEqual(['aws --sign-in', 'aws --sign-in']);
  expect(text()).toContain('It is gone');
});

test('a machine that lets in one address can let this Mac in again, also before it is finished', async () => {
  for (const [id, at, label] of [
    ['azure', undefined, 'Let this Mac in again'],
    ['aws', 'connect', 'Let this Mac in again'],
    ['aws', 'network', undefined],
    ['google', undefined, 'Sign in to Google again'],
  ] as const) {
    await open(
      { ...MADE, cloud: { id, account: '1', project: '1', zone: 'x', ...(at && { at }) } },
      [],
    );
    await act(async () => {
      document
        .querySelector('[aria-label="harbor-box actions"]')
        ?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 }));
    });
    const items = [...document.querySelectorAll('[role="menuitem"]')].map((one) => one.textContent);
    const again = items.filter((item) => item?.endsWith('again'));
    expect(again).toEqual(label ? [label] : []);
  }
});
