// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { button, click, envelope, failure, fill, labelled } from '@/lib/testing';
import { bitbucket, codeOf, github, open, paste, project } from './codeFixture';

test('GitHub signs in with a code to type in the browser, and its projects are read again', async () => {
  let host = github();
  const { machines, say, text, onClose } = await open(() => codeOf({ hosts: [host] }));
  // Which projects wait for it needs no word.
  expect(text()).not.toContain('reef');
  expect(text()).toContain('Whoever can sign in to tide can use these accounts from there.');
  expect(button('Skip for now')).toBeTruthy();
  await click(labelled('Sign in to GitHub'));
  expect(machines.calls).toEqual(['sign in to github on tide']);
  await say({ type: 'page', url: 'https://github.com/login/device', code: 'ABCD-1234' });
  expect(text()).toContain('ABCD-1234');
  expect(button('Copy')).toBeTruthy();
  host = github({ state: 'signed-in', account: 'ada', projects: [project('reef', 'github.com')] });
  await say({ type: 'end', ok: true });
  expect(text()).toContain('GitHub Signed in');
  expect(labelled('Accounts')?.textContent).toContain('ada');
  expect(text()).not.toContain('reef');
  expect(text()).not.toContain('Limit or take back');
  expect(button('Skip for now')).toBeUndefined();
  await click(button('Done'));
  expect(onClose).toHaveBeenCalled();
});

test('Bitbucket asks for its terms, an email and one token, all in its row', async () => {
  const { mac, machines, say, text, written } = await open(() =>
    codeOf({ hosts: [bitbucket({ installed: false })] }),
  );
  expect(text()).toContain('You make one token');
  expect(document.querySelector('a[href="https://example.com/agreement"]')).toBeTruthy();
  expect(machines.calls).toEqual([]);
  await click(labelled('Agree and sign in to Bitbucket'));
  expect(machines.calls).toEqual(['sign in to bitbucket on tide, terms agreed']);
  const url = 'https://id.atlassian.com/x';
  await say({ type: 'token', url, scopes: ['read:workspace'], uses: ['to know what is yours'] });
  expect(text()).toContain('press "Create API token with scopes"');
  expect(text()).toContain('Choose Bitbucket');
  expect(labelled('Permissions')?.textContent).toContain('read:workspace');
  expect(labelled('Copy read:workspace')).toBeTruthy();
  await paste('invented-token', 'ada@example.com');
  expect(written.map((line) => JSON.parse(line))).toEqual([
    { code: 'ada@example.com invented-token' },
  ]);
  await say({ type: 'again', lacks: 'read:workspace' });
  expect(text()).toContain('That token does not have read:workspace.');
  await say({ type: 'again' });
  // Bitbucket mostly answers the same for a token without scopes as for a wrong one.
  expect(text()).toContain('That email and token were not accepted.');
  expect(text()).toContain('A token made without scopes does not work either');
  await say({ type: 'again', lacks: 'scopes' });
  expect(text()).toContain('That token has no permissions.');
  // Only the token is typed again.
  await paste('second-token');
  expect(JSON.parse(written[1] ?? '')).toEqual({ code: 'ada@example.com second-token' });
  expect(text()).not.toContain('invented-token');
  expect(JSON.stringify(mac.calls)).not.toContain('invented-token');
});

test('only a project that no account reads is named, with why and one button', async () => {
  const { text } = await open(() =>
    codeOf({
      hosts: [
        github({
          state: 'signed-in',
          projects: [
            project('cove', 'github.com'),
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
  expect(text()).not.toContain('cove');
  expect(text()).toContain('No account here can read it at GitHub.');
  expect(labelled('Add another account for reef')).toBeTruthy();
  expect(labelled('Check again for kelp')).toBeTruthy();
  expect(text()).toContain('3 projects cannot reach their code yet');
  expect(button('Done')).toBeTruthy();
  expect(text()).toContain("github-work, which is github.com in this Mac's SSH config");
  expect(text()).toContain('Mesa has no sign-in for git.example.com.');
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

test('the name on commits is asked for only where this Mac has none, and signing out says when it fails', async () => {
  const { mac, text } = await open(
    () =>
      codeOf({
        hosts: [github({ state: 'signed-in', account: 'ada' })],
        identity: { name: null, email: null },
        identityHere: { name: null, email: null },
      }),
    {
      'machines code': (args) =>
        args.some((arg) => arg.startsWith('--sign-out'))
          ? failure('tide does not answer')
          : envelope(
              codeOf({
                hosts: [github({ state: 'signed-in', account: 'ada' })],
                identity: { name: null, email: null },
                identityHere: { name: null, email: null },
              }),
            ),
    },
  );
  const set = () => mac.calls.filter((call) => call.some((arg) => arg.startsWith('--commit')));
  expect(text()).toContain('Git on tide has none yet.');
  expect(set()).toEqual([]);
  const [as, email] = document.querySelectorAll<HTMLInputElement>('form input');
  if (!as || !email) throw new Error('no fields');
  await fill(as, 'Ada');
  await fill(email, 'ada@example.com');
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
  await click(labelled('Sign out of ada'));
  expect(text()).toContain('tide does not answer');
});

test("a name that git there did not take is asked for, with this Mac's in the fields", async () => {
  await open(() => codeOf({ identity: { name: null, email: null } }));
  const fields = [...document.querySelectorAll<HTMLInputElement>('form input')];
  expect(fields.map(({ value }) => value)).toEqual(['Ada', 'ada@example.com']);
});

test('signed out again, the row starts anew, and says nothing of before', async () => {
  let host = github();
  const { say, text } = await open(() => codeOf({ hosts: [host] }));
  await click(labelled('Sign in to GitHub'));
  host = github({ state: 'signed-in', account: 'ada' });
  await say({ type: 'end', ok: true });
  host = github();
  await click(labelled('Sign out of ada'));
  expect(labelled('Sign in to GitHub')).toBeTruthy();
  expect(text()).not.toContain('does not show it as signed in');
});

test('one that is not finished can be left', async () => {
  const { text } = await open(() =>
    codeOf({ hosts: [github({ state: 'unfinished', account: 'ada' })] }),
  );
  expect(text()).toContain('The sign-in is not finished.');
  expect(labelled('Sign out of ada')).toBeTruthy();
});
