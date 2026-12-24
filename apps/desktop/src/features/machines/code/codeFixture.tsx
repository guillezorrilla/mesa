import type { CodeHost, CodeProject, MachineCode } from '@mesa/core';
import { act } from 'react';
import { vi } from 'vitest';
import { createClient } from '@/lib/client';
import { PlaceContext, THIS_MAC } from '@/lib/place/usePlace';
import {
  envelope,
  fakeBridge,
  fakeFollows,
  fakeMachines,
  fakePlatform,
  fill,
  renderWithMesa,
} from '@/lib/testing';
import { MachineDialog } from '../dialog/MachineDialog';

export const project = (
  name: string,
  host: string,
  why: CodeProject['why'] = null,
): CodeProject => ({
  name,
  host,
  alias: null,
  ok: !why,
  why,
});
type Known = Exclude<CodeHost, { id: null }>;
export const github = (over: Partial<Known> = {}): Known => ({
  id: 'github',
  host: 'github.com',
  name: 'GitHub',
  state: 'not-signed-in',
  account: null,
  accounts: [],
  extra: null,
  installed: true,
  terms: [],
  manage: 'https://github.com/settings/applications',
  command: 'gh auth login',
  install: 'apt-get install gh',
  projects: [project('reef', 'github.com', 'not-signed-in')],
  ...over,
});
export const bitbucket = (over: Partial<Known> = {}): Known => ({
  ...github(),
  id: 'bitbucket',
  host: 'bitbucket.org',
  name: 'Bitbucket',
  terms: [
    { name: 'customer agreement', url: 'https://example.com/agreement' },
    { name: 'privacy policy', url: 'https://example.com/privacy' },
  ],
  command: 'twg login',
  projects: [project('cove', 'bitbucket.org', 'not-signed-in')],
  ...over,
});
export const codeOf = (over: Partial<MachineCode> = {}): MachineCode => ({
  machine: 'tide',
  terminal: 'ssh -t tide-pool',
  hosts: [github()],
  identity: { name: 'Ada', email: 'ada@example.com' },
  identityHere: { name: 'Ada', email: 'ada@example.com' },
  waits: [],
  ...over,
});

/** The page of the machine `tide`, whose `mesa machines code` says what `read` gives. */
export async function open(
  read: () => MachineCode,
  answers: Parameters<typeof fakeBridge>[0] = {},
) {
  const mac = fakeBridge({ 'machines code': () => envelope(read()), ...answers });
  const machines = fakeMachines();
  const follows = fakeFollows();
  const written: string[] = [];
  follows.host.write = async (_, line) => void written.push(line);
  const onClose = vi.fn();
  const byTestId = await renderWithMesa(
    <PlaceContext value={{ ...THIS_MAC, mac: createClient(mac.bridge) }}>
      <MachineDialog view={{ view: 'code', name: 'tide' }} onView={() => {}} onClose={onClose} />
    </PlaceContext>,
    mac.bridge,
    fakePlatform({ machines: machines.host, follow: follows.host }),
  );
  const text = () => byTestId('machine-dialog')[0]?.textContent ?? '';
  const say = (line: object) => act(async () => follows.push(line));
  return { mac, machines, written, onClose, text, say };
}
export const labelled = (label: string) =>
  document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;
/** Gives a pasted secret, after an email where one is asked. */
export const paste = async (text: string, email?: string) => {
  const field = document.querySelector<HTMLInputElement>(
    'input[aria-label="Your Atlassian email"]',
  );
  if (email && field) await fill(field, email);
  const input = document.querySelector<HTMLInputElement>('input[type="password"]');
  if (!input) throw new Error('nothing to paste into');
  input.value = text;
  await act(async () => {
    input.form?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
  });
};
