// @vitest-environment happy-dom
import type { Machine } from '@mesa/core';
import { act } from 'react';
import { expect, test, vi } from 'vitest';
import { createClient } from '@/lib/client';
import { PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import { button, click, envelope, failure, fakeBridge, renderWithMesa } from '@/lib/testing';
import { codeOf, github, project } from './code/codeFixture';
import { MachinesSettingsPanel } from './MachinesSettingsPanel';

const SILENT = 'Mesa on this Mac did not answer.';
const TIDE: Machine = { name: 'tide', alias: 'tide-pool', profile: 'default' };
const OWN: Machine = { name: 'cove', address: 'otter@203.0.113.10', profile: 'default' };

async function open(machine: Machine, answers: Parameters<typeof fakeBridge>[0] = {}) {
  const mac = fakeBridge(answers);
  const place = {
    ...THIS_MAC,
    mac: createClient(mac.bridge),
    known: { machines: [machine], version: '1.0.0' },
    work: vi.fn(),
    undo: vi.fn(),
  };
  await renderWithMesa(
    <PlaceContext value={place}>
      <MachinesSettingsPanel onOpen={() => {}} />
    </PlaceContext>,
    mac.bridge,
  );
  const text = () => document.body.textContent ?? '';
  const item = async (label: string) => {
    const menu = document.querySelector(`[aria-label="${machine.name} actions"]`);
    await act(async () => {
      menu?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 }));
    });
    const items = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')];
    const found = items.find((each) => each.textContent === label);
    if (found) await click(found);
    return items.map((each) => each.textContent);
  };
  return { mac, place, text, item };
}

test('a machine whose test or removal got no answer says so', async () => {
  // It answers neither command, as a mesa that was stopped.
  const { text, item } = await open(TIDE);
  await item('Test the connection');
  expect(text()).toContain(SILENT);
  expect(text()).not.toContain('Trying it');
  await click(button('Remove'));
  await click(button('Remove from Mesa'));
  expect(text()).toContain(SILENT);
});

test('removing says that the machine stays, and what could not be tidied up there', async () => {
  const { mac, text } = await open(OWN, {
    'machines remove': () => envelope({ ...OWN, keyLeft: true }),
  });
  expect(text()).toContain('otter@203.0.113.10. Profile default');
  await click(button('Remove'));
  expect(text()).toContain('deletes the key it made for it');
  expect(text()).toContain('The machine itself stays');
  await click(button('Keep it'));
  expect(mac.calls.some((call) => call.includes('remove'))).toBe(false);
  await click(button('Remove'));
  await click(button('Remove from Mesa'));
  expect(mac.calls).toContainEqual(['--json', 'machines', 'remove', '--', 'cove']);
  expect(text()).toContain("The line of Mesa's key could not be taken out on cove.");
});

test('a copy of its notes is offered, and the undo only where something was copied', async () => {
  const none = await open(TIDE, {
    'machines moves': () => envelope([]),
    'machines vault sync': () => envelope({}),
  });
  expect(await none.item('Keep a copy of its notes here')).not.toContain('Undo the copy');
  expect(none.mac.calls).toContainEqual(['--json', 'machines', 'vault', 'sync', '--', 'tide']);
});

test('the undo and the work of a machine open their own pages', async () => {
  const { place, item } = await open(TIDE, {
    'machines moves': () => envelope([{ to: 'tide', state: 'copied' }]),
  });
  await item('Undo the copy');
  expect(place.undo).toHaveBeenCalledWith('tide');
  await item('Agents and your work');
  expect(place.work).toHaveBeenCalledWith('tide');
});

test('the account of a project is changed in Settings, and a refused one is said', async () => {
  const account = (name: string) => ({ name, active: name === 'otter', ended: false, made: true });
  const reef = { ...project('reef', 'github.com'), account: 'otter' };
  const host = github({
    state: 'signed-in',
    accounts: [account('otter'), account('heron')],
    projects: [reef],
  });
  const { mac, text, item } = await open(TIDE, {
    'machines code': (args) =>
      args.includes('--use=reef')
        ? failure('heron cannot read reef')
        : envelope(codeOf({ hosts: [host] })),
  });
  await item('Accounts of its projects');
  const select = document.querySelector<HTMLSelectElement>('[aria-label="Account for reef"]');
  expect(select?.value).toBe('otter');
  await act(async () => {
    if (select) select.value = 'heron';
    select?.dispatchEvent(new Event('change', { bubbles: true }));
  });
  expect(mac.calls).toContainEqual([
    '--json',
    'machines',
    'code',
    '--use=reef',
    '--account=heron',
    '--',
    'tide',
  ]);
  expect(text()).toContain('heron cannot read reef');
});

test('a machine that is still being made says what its cloud does now', async () => {
  const cloud = {
    id: 'google',
    account: 'otter',
    project: 'reef-1',
    zone: 'a',
    at: 'create',
  } as const;
  const { text } = await open({ ...OWN, cloud: { ...cloud, now: 'Making the machine' } });
  expect(text()).toContain('Making the machine. It may cost money until you delete it.');
});
