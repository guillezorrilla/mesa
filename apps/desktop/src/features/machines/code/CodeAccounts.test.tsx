// @vitest-environment happy-dom
import type { CodeAccount } from '@mesa/core';
import { expect, test } from 'vitest';
import { button, click, labelled } from '@/lib/testing';
import { bitbucket, codeOf, github, open, project } from './codeFixture';

const account = (name: string, over: Partial<CodeAccount> = {}): CodeAccount => ({
  name,
  active: false,
  ended: false,
  made: true,
  ...over,
});
const reef = { ...project('reef', 'github.com'), account: 'ada' };
const two = (over: Parameters<typeof github>[0] = {}) =>
  github({
    state: 'signed-in',
    account: 'ada',
    accounts: [account('ada', { active: true }), account('kelp')],
    projects: [reef],
    ...over,
  });

test('one account has its sign out, and a button for another', async () => {
  let host = github({
    state: 'signed-in',
    account: 'ada',
    accounts: [account('ada', { active: true })],
    projects: [project('reef', 'github.com'), project('cove', 'github.com', 'no-access')],
  });
  const { machines, say, text } = await open(() => codeOf({ hosts: [host] }));
  expect(labelled('Accounts')?.textContent).toBe('adaSign out');
  // Once, beside the project that this account cannot read.
  expect(text().split('Add another account')).toHaveLength(2);
  expect(text()).toContain('1 project cannot reach its code yet');
  await click(labelled('Add another account for cove'));
  expect(machines.calls).toEqual(['sign in to github on tide, one more']);
  await say({ type: 'page', url: 'https://github.com/login/device', code: 'ABCD-1234' });
  expect(text()).toContain('ABCD-1234');
  await say({ type: 'end', ok: false, reason: 'same' });
  expect(text()).toContain('That account was signed in already.');
  await click(button('Add another account'));
  host = two({ projects: [reef, { ...project('cove', 'github.com'), account: 'kelp' }] });
  await say({ type: 'end', ok: true });
  expect(labelled('Accounts')?.textContent).toContain('kelp');
  expect(text()).not.toContain('cove');
  expect(text()).not.toContain('does not show it as signed in');
});

test('two accounts each have their sign out, and nothing of the projects is asked', async () => {
  const { mac, text } = await open(() => codeOf({ hosts: [two()] }));
  expect(button('Add another account')).toBeTruthy();
  expect(text()).not.toContain('GH_TOKEN');
  expect(labelled('Account for reef')).toBeUndefined();
  await click(labelled('Sign out of kelp'));
  expect(mac.calls.filter((call) => call.includes('--sign-out=github'))).toEqual([
    ['--json', 'machines', 'code', '--sign-out=github', '--account=kelp', '--', 'tide'],
  ]);
});

test('one that has ended is signed in to again from its line', async () => {
  const accounts = [
    account('ada', { active: true }),
    account('kelp', { ended: true, made: false }),
  ];
  const { machines, text } = await open(() => codeOf({ hosts: [two({ accounts })] }));
  expect(text()).toContain('Signed in by hand there');
  expect(labelled('Sign out of kelp')).toBeUndefined();
  await click(labelled('Sign in again as kelp'));
  expect(machines.calls).toEqual(['sign in to github on tide, one more']);
});

test('the Atlassian sign-in is an extra of Bitbucket in one line', async () => {
  let host = bitbucket({ state: 'signed-in', account: 'ada@example.com', extra: false });
  const { machines, say, text, written } = await open(() => codeOf({ hosts: [host] }));
  expect(text()).toContain('Jira and Confluence need one more sign-in. You can skip it.');
  await click(labelled('Sign in to Jira and Confluence'));
  expect(machines.calls).toEqual(['sign in to bitbucket on tide, one more']);
  await say({ type: 'choose', names: ['lantern', 'harbor'] });
  await click(button('harbor'));
  expect(written.map((line) => JSON.parse(line))).toEqual([{ code: 'harbor' }]);
  host = { ...host, extra: true };
  await say({ type: 'end', ok: true });
  expect(text()).toContain('Jira and Confluence are signed in too.');
  expect(labelled('Sign in to Jira and Confluence')).toBeUndefined();
});
