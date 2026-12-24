// @vitest-environment happy-dom
import type { CodeHost, CodeProject, MachineCode } from '@mesa/core';
import { act } from 'react';
import { expect, test, vi } from 'vitest';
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
  renderWithMesa,
} from '@/lib/testing';
import { MachineDialog } from '../dialog/MachineDialog';

const project = (name: string, host: string, why: CodeProject['why'] = null): CodeProject => ({
  name,
  host,
  alias: null,
  ok: !why,
  why,
});
type Known = Exclude<CodeHost, { id: null }>;
const github = (over: Partial<Known> = {}): Known => ({
  id: 'github',
  host: 'github.com',
  name: 'GitHub',
  state: 'not-signed-in',
  account: null,
  installed: true,
  terms: [],
  manage: 'https://github.com/settings/applications',
  command: 'gh auth login',
  install: 'apt-get install gh',
  projects: [project('reef', 'github.com', 'not-signed-in')],
  ...over,
});
const bitbucket = (over: Partial<Known> = {}): Known => ({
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
const codeOf = (over: Partial<MachineCode> = {}): MachineCode => ({
  machine: 'tide',
  terminal: 'ssh -t tide-pool',
  hosts: [github()],
  identity: { name: 'Ada', email: 'ada@example.com' },
  identityHere: { name: 'Ada', email: 'ada@example.com' },
  waits: [],
  ...over,
});

async function open(read: () => MachineCode, answers: Parameters<typeof fakeBridge>[0] = {}) {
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
const labelled = (label: string) =>
  document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;
const paste = async (text: string) => {
  const input = document.querySelector<HTMLInputElement>('input[type="password"]');
  if (!input) throw new Error('nothing to paste into');
  input.value = text;
  await act(async () => {
    input.form?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
  });
};

test('GitHub signs in with a code to type in the browser, and its projects are read again', async () => {
  let host = github();
  const { machines, say, text, onClose } = await open(() => codeOf({ hosts: [host] }));
  expect(text()).toContain('Needed for reef');
  expect(text()).toContain('Whoever can sign in to tide can use these accounts from there.');
  expect(button('Skip for now')).toBeTruthy();
  await click(labelled('Sign in to GitHub'));
  expect(machines.calls).toEqual(['sign in to github on tide']);
  await say({ type: 'page', url: 'https://github.com/login/device', code: 'ABCD-1234' });
  expect(text()).toContain('ABCD-1234');
  expect(button('Copy')).toBeTruthy();
  host = github({ state: 'signed-in', account: 'ada', projects: [project('reef', 'github.com')] });
  await say({ type: 'end', ok: true });
  expect(text()).toContain('Signed in as ada');
  expect(text()).toContain('Git can read reef');
  await click(button('Done'));
  expect(onClose).toHaveBeenCalled();
});

test('Bitbucket asks for its terms, a site and one token, all in its row', async () => {
  const { mac, machines, say, text, written } = await open(() =>
    codeOf({ hosts: [bitbucket({ installed: false })] }),
  );
  expect(text()).toContain('covers Jira and Confluence too');
  expect(document.querySelector('a[href="https://example.com/agreement"]')).toBeTruthy();
  expect(machines.calls).toEqual([]);
  await click(labelled('Agree and sign in to Bitbucket'));
  expect(machines.calls).toEqual(['sign in to bitbucket on tide, terms agreed']);
  await say({ type: 'choose', names: ['lantern', 'harbor'] });
  await click(button('harbor'));
  await say({ type: 'token', url: 'https://id.atlassian.com/x', scopes: ['read:repository'] });
  expect(text()).toContain('read:repository');
  await paste('invented-token');
  expect(written.map((line) => JSON.parse(line))).toEqual([
    { code: 'harbor' },
    { code: 'invented-token' },
  ]);
  await say({ type: 'again' });
  expect(text()).toContain('That token was not accepted.');
  expect(text()).not.toContain('invented-token');
  expect(JSON.stringify(mac.calls)).not.toContain('invented-token');
});

test('a project git does not get to is named with why', async () => {
  const { text } = await open(() =>
    codeOf({
      hosts: [
        github({
          state: 'signed-in',
          projects: [
            project('reef', 'github.com', 'no-access'),
            {
              ...project('kelp', 'github-work', 'alias'),
              alias: 'github-work',
              aliasOf: 'github.com',
            },
          ],
        }),
        {
          id: null,
          state: 'no-button',
          host: 'git.example.com',
          name: 'git.example.com',
          projects: [project('buoy', 'git.example.com', 'no-button')],
        },
      ],
      waits: [{ kind: 'bot', name: 'scout', project: 'buoy', host: 'git.example.com', on: true }],
    }),
  );
  expect(text()).toContain('GitHub has no such repository, or this account may not see it.');
  expect(text()).toContain("github-work, which is github.com in this Mac's SSH config");
  expect(text()).toContain('Mesa has no sign-in for git.example.com.');
  expect(text()).toContain('A bot on buoy, which needs git.example.com');
});

test('one that ended is signed in to again, and one that failed gives the command', async () => {
  const { say, text } = await open(() => codeOf({ hosts: [github({ state: 'ended' })] }));
  expect(text()).toContain('The sign-in has ended.');
  await click(labelled('Sign in again to GitHub'));
  await say({ type: 'end', ok: false, reason: 'refused' });
  expect(text()).toContain('It did not sign in.');
  expect(text()).toContain('gh auth login');
  await click(labelled('Try again to GitHub'));
  await say({ type: 'end', ok: false, reason: 'install' });
  expect(text()).toContain('apt-get install gh');
  expect(labelled('Try again to GitHub')).toBeTruthy();
});

test('the name on commits is set only on a press, and signing out says when it fails', async () => {
  const { mac, text } = await open(
    () =>
      codeOf({
        hosts: [github({ state: 'signed-in', account: 'ada' })],
        identity: { name: null, email: null },
      }),
    {
      'machines code': (args) =>
        args.some((arg) => arg.startsWith('--sign-out'))
          ? failure('tide does not answer')
          : envelope(
              codeOf({
                hosts: [github({ state: 'signed-in', account: 'ada' })],
                identity: { name: null, email: null },
              }),
            ),
    },
  );
  const set = () => mac.calls.filter((call) => call.some((arg) => arg.startsWith('--commit')));
  expect(text()).toContain('Git on tide has none yet.');
  expect(set()).toEqual([]);
  await click(button('Use these'));
  expect(set()).toEqual([
    [
      '--json',
      'machines',
      'code',
      '--commit-name=Ada',
      '--commit-email=ada@example.com',
      '--',
      'tide',
    ],
  ]);
  await click(labelled('Sign out of GitHub'));
  expect(text()).toContain('tide does not answer');
});

test('signed out again, the row starts anew, and an unfinished one can be left too', async () => {
  let host = github();
  const { say, text } = await open(() => codeOf({ hosts: [host] }));
  await click(labelled('Sign in to GitHub'));
  host = github({ state: 'signed-in', account: 'ada' });
  await say({ type: 'end', ok: true });
  host = github();
  await click(labelled('Sign out of GitHub'));
  expect(labelled('Sign in to GitHub')).toBeTruthy();
  expect(text()).not.toContain('does not show it as signed in');
  host = github({ state: 'unfinished', account: 'ada' });
  await click(button('Check again'));
  expect(text()).toContain('The sign-in is not finished.');
  expect(labelled('Sign out of GitHub')).toBeTruthy();
});
