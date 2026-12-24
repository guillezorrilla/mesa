// @vitest-environment happy-dom
import type { CodeAccount } from '@mesa/core';
import { expect, test } from 'vitest';
import { button, choose, click, envelope, failure, labelled } from '@/lib/testing';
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

test('one account looks as it did, with a button for another', async () => {
  let host = github({
    state: 'signed-in',
    account: 'ada',
    accounts: [account('ada', { active: true })],
    projects: [project('reef', 'github.com'), project('cove', 'github.com', 'no-access')],
  });
  const { machines, say, text } = await open(() => codeOf({ hosts: [host] }));
  expect(text()).toContain('Signed in as ada');
  expect(text()).toContain('Git can read reef');
  expect(text()).not.toContain('gh typed on');
  expect(labelled('Accounts')).toBeUndefined();
  // Once, beside the project that this account cannot read.
  expect(text().split('Add another account')).toHaveLength(2);
  await click(labelled('Add another account for cove'));
  expect(machines.calls).toEqual(['sign in to github on tide, one more']);
  await say({ type: 'page', url: 'https://github.com/login/device', code: 'ABCD-1234' });
  expect(text()).toContain('ABCD-1234');
  await say({ type: 'end', ok: false, reason: 'same' });
  expect(text()).toContain('That account was signed in already.');
  await click(button('Add another account'));
  host = two({ projects: [reef, { ...project('cove', 'github.com'), account: 'kelp' }] });
  await say({ type: 'end', ok: true });
  expect(text()).not.toContain('Signed in as ada');
  expect(labelled('Accounts')?.textContent).toContain('kelp');
  expect(text()).not.toContain('does not show it as signed in');
});

test('each of two accounts has its own sign out, and each project its account', async () => {
  let refuse = false;
  const { mac, text } = await open(() => codeOf(), {
    'machines code': (args) =>
      refuse && args.includes('--use=reef')
        ? failure('kelp cannot read tide/reef, so nothing changed')
        : envelope(codeOf({ hosts: [two()] })),
  });
  expect(text()).toContain('gh typed on tide uses ada. For kelp');
  // In the foot, as each project has an account.
  expect(button('Add another account')).toBeTruthy();
  expect(text()).toContain('GH_TOKEN=$(gh auth token --user kelp)');
  const select = () => labelled('Account for reef') as HTMLSelectElement;
  expect(select().value).toBe('ada');
  await choose(select(), 'kelp');
  const sent = (flag: string) => mac.calls.filter((call) => call.includes(flag));
  expect(sent('--use=reef')).toEqual([
    ['--json', 'machines', 'code', '--use=reef', '--account=kelp', '--', 'tide'],
  ]);
  refuse = true;
  await choose(select(), 'kelp');
  expect(text()).toContain('kelp cannot read tide/reef, so nothing changed');
  await click(labelled('Sign out of kelp'));
  expect(sent('--sign-out=github')).toEqual([
    ['--json', 'machines', 'code', '--sign-out=github', '--account=kelp', '--', 'tide'],
  ]);
});

test('a project that no account reads is named, and one that both read waits for a choice', async () => {
  const { text, machines } = await open(() =>
    codeOf({
      hosts: [
        two({
          accounts: [
            account('ada', { active: true }),
            account('kelp', { ended: true, made: false }),
          ],
          projects: [
            project('cove', 'github.com', 'no-access'),
            project('reef', 'github.com', 'choose'),
          ],
        }),
      ],
    }),
  );
  expect(text()).toContain('None of these accounts can read it.');
  expect(labelled('Add another account for cove')).toBeTruthy();
  expect(text()).toContain('More than one account can read it.');
  expect((labelled('Account for reef') as HTMLSelectElement).value).toBe('');
  expect(text()).toContain('Signed in by hand there');
  expect(labelled('Sign out of kelp')).toBeUndefined();
  await click(labelled('Sign in again as kelp'));
  expect(machines.calls).toEqual(['sign in to github on tide, one more']);
});

test('the Atlassian sign-in is an extra of Bitbucket that says what it adds', async () => {
  let host = bitbucket({ state: 'signed-in', account: 'ada@example.com', extra: false });
  const { machines, say, text, written } = await open(() => codeOf({ hosts: [host] }));
  expect(text()).toContain('adds Jira, Confluence, and twg typed by you or an agent');
  await click(labelled('Sign in to Atlassian'));
  expect(machines.calls).toEqual(['sign in to bitbucket on tide, one more']);
  await say({ type: 'choose', names: ['lantern', 'harbor'] });
  await click(button('harbor'));
  expect(written.map((line) => JSON.parse(line))).toEqual([{ code: 'harbor' }]);
  host = { ...host, extra: true };
  await say({ type: 'end', ok: true });
  expect(text()).toContain('Signed in to Atlassian too');
  expect(labelled('Sign in to Atlassian')).toBeUndefined();
});
