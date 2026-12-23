// @vitest-environment happy-dom
import type { JoinedLibrary, OwnCopy, OwnCopyDiff, SkillInventoryRow } from '@mesa/core';
import { expect, test } from 'vitest';
import { LibrarySettingsPanel } from '@/features/settings/LibrarySettingsPanel';
import { SkillsTab } from '@/features/skills/SkillsTab';
import { click, envelope, failure, fakeBridge, fill, renderWithMesa } from '@/lib/testing';
import { JoinLibraryDialog } from './JoinLibraryDialog';

const PULL = 'https://github.com/lantern-cove/library/pull/12';
const library: JoinedLibrary = {
  joined: true,
  name: 'Lantern Cove',
  url: 'https://github.com/lantern-cove/library',
  host: 'GitHub',
  repository: 'lantern-cove/library',
  start: 'a'.repeat(40),
  way: 'pull-requests',
  started: false,
  asksApproval: null,
  approvalRule: 'Add a rule for the branch main.',
  rulesPage: 'https://github.com/lantern-cove/library/settings/rules',
  joinedAt: '2026-12-20T10:00:00.000Z',
  version: {
    number: 3,
    commit: 'b'.repeat(40),
    title: 'Add the margin',
    author: 'ada',
    approver: 'cy',
    url: 'https://github.com/lantern-cove/library/pull/4',
  },
  skills: [
    { name: 'tide-check', on: true },
    { name: 'moon-notes', on: false },
  ],
  drafts: [],
  off: ['moon-notes'],
  roles: 0,
  refused: [],
  checkedAt: '2026-12-22T10:00:00.000Z',
};
const copy: OwnCopy = {
  name: 'tide-check',
  used: true,
  unread: false,
  sent: null,
  stands: null,
  url: null,
  behind: false,
  new: false,
  path: '/h/tide-check',
};
const diff: OwnCopyDiff = {
  ...copy,
  id: 'seen-1',
  files: [
    {
      path: 'skills/tide-check/SKILL.md',
      kind: 'changed',
      program: false,
      wasProgram: false,
      rows: [
        { kind: 'del', hidden: false, text: 'Add 0.3 m.' },
        { kind: 'add', hidden: true, text: 'Add 0.5 m.<U+200B>' },
      ],
    },
  ],
};
const row: SkillInventoryRow = {
  id: 'company:tide-check',
  name: 'tide-check',
  description: 'Says whether a tide is safe',
  path: '/h/library/skills/tide-check',
  scope: 'company',
  source: 'company',
  enabled: true,
  providers: ['claude'],
  supportFiles: [],
  writable: false,
  readOnlyReason: 'the company library owns it',
  conflicts: [],
  disabledFor: [],
  precedence: 'only-discovered-source',
};
const button = (text: string) =>
  [...document.querySelectorAll('button')].find((one) => one.textContent?.trim() === text);
const text = () => document.body.textContent ?? '';
const last = (calls: string[][], command: string) =>
  calls.filter((args) => args[1] === 'library' && args[2] === command).at(-1);

const skillsTab = (bridge: ReturnType<typeof fakeBridge>['bridge']) =>
  renderWithMesa(
    <SkillsTab project="harbour" onDirtyChange={() => {}} onAgentSettings={() => {}} />,
    bridge,
  );

test('the skills of the company are a tab, with the ones switched off', async () => {
  const { bridge, calls } = fakeBridge({
    'library status': () => envelope(library),
    'library skill': () => envelope({}),
    'skills list': () =>
      envelope([row, { ...row, id: 'company:moon-notes', name: 'moon-notes', enabled: false }]),
  });
  await skillsTab(bridge);
  await click(button('Lantern Cove (2)'));
  expect(text()).toContain('Says whether a tide is safe');
  expect(text()).toContain('Off on this Mac');
  await click(button('Switch on'));
  expect(last(calls, 'skill')?.slice(-4)).toEqual(['--enabled', 'true', '--', 'moon-notes']);
});

test('an own version is proposed as exactly what was read, and its pull request is shown', async () => {
  let sent = false;
  const { bridge, calls } = fakeBridge({
    'library status': () =>
      envelope({
        ...library,
        drafts: [sent ? { ...copy, sent: 12, stands: 'open', url: PULL } : copy],
      }),
    'library diff': () => envelope(diff),
    'library propose': () => {
      sent = true;
      return envelope({ number: 12, url: PULL });
    },
    'skills list': () => envelope([row]),
    'skills read': () => envelope({ text: 'Add 0.5 m.', revision: 'r1' }),
  });
  await skillsTab(bridge);
  await click(button('Lantern Cove (1)'));
  await click(
    [...document.querySelectorAll('button')].find((b) => b.textContent?.includes('tide')),
  );
  expect(text()).toContain('You are using your own version');
  await click(button('Propose to Lantern Cove'));
  expect(text()).toContain('Put in: Add 0.5 m.<U+200B>');
  const send = button('Open the pull request') as HTMLButtonElement;
  expect(send.disabled).toBe(true);
  await fill(document.getElementById('library-why') as HTMLTextAreaElement, 'It is safer.');
  await click(send);
  expect(last(calls, 'propose')).toContain('--seen=seen-1');
  expect(text()).toContain('Pull request 12 is open');
  await click(button('Done'));
  expect(text()).toContain('Pull request 12 waits for an approval.');
});

test('a refused proposal says why and shows the difference again', async () => {
  const { bridge, calls } = fakeBridge({
    'library status': () => envelope({ ...library, drafts: [copy] }),
    'library diff': () => envelope(diff),
    'library propose': () => failure('it looks like it has a key in it', 'usage'),
  });
  await renderWithMesa(<LibrarySettingsPanel />, bridge);
  await click(button('Propose to Lantern Cove'));
  await fill(document.getElementById('library-why') as HTMLTextAreaElement, 'Faster.');
  await click(button('Open the pull request'));
  expect(text()).toContain('it looks like it has a key in it');
  expect(calls.filter((args) => args[2] === 'diff')).toHaveLength(2);
});

test('settings keep saying what this Mac refused and that no approval is asked for', async () => {
  const { bridge } = fakeBridge({
    'library status': () =>
      envelope({
        ...library,
        started: true,
        asksApproval: false,
        version: { ...library.version, approver: null },
        refused: [{ kind: 'merge', number: 4, why: 'tide-check runs a command as it loads' }],
      }),
  });
  await renderWithMesa(<LibrarySettingsPanel />, bridge);
  expect(text()).toContain('tide-check runs a command as it loads');
  expect(text()).toContain('GitHub shows it as merged. This Mac keeps version 3');
  expect(text()).toContain('GitHub does not ask for an approval');
  expect(text()).toContain('GitHub names no approver');
});

test('a library is started at Bitbucket, which says what a person has to set there', async () => {
  const { bridge, calls } = fakeBridge({
    'library status': () => envelope({ joined: false }),
    'library start': () =>
      envelope({
        host: 'Bitbucket',
        repository: 'bitbucket.org/lantern-cove/mesa-library',
        name: 'Lantern Cove',
        invitation: 'mesa://library#abc',
        access: 'https://bitbucket.org/lantern-cove/mesa-library/admin',
        approvalRule: 'That needs the Premium plan.',
        said: '',
        state: { asksApproval: false },
      }),
  });
  await renderWithMesa(<LibrarySettingsPanel />, bridge);
  await click(button('Start...'));
  await click(button('Bitbucket'));
  expect(text()).toContain('Mesa cannot set the approval on Bitbucket');
  await fill(document.getElementById('library-company') as HTMLInputElement, 'lantern-cove');
  await fill(document.getElementById('library-name') as HTMLInputElement, 'Lantern Cove');
  await click(button('Start the library'));
  expect(last(calls, 'start')).toContain('--host=bitbucket');
  expect(text()).toContain('Bitbucket does not ask for an approval there');
  expect(text()).toContain('needs the Premium plan');
  expect(text()).toContain('Give them access on Bitbucket');
});

test('what the company decides of the library is shown and not offered', async () => {
  const shown = async (status: object) => {
    const { bridge } = fakeBridge({ 'library status': () => envelope(status) });
    await renderWithMesa(<LibrarySettingsPanel />, bridge);
  };
  await shown({ joined: false, company: 'off' });
  // A section without a row hides itself.
  const rows = () => document.querySelectorAll('#settings-library [data-setting-row]').length;
  expect(rows()).toBe(1);
  expect(text()).toContain('Shared skills are off');
  expect(text()).not.toContain('Start a library');

  await shown({ joined: false, company: 'this-profile', waiting: 'Sign in to GitHub first.' });
  expect(rows()).toBe(1);
  expect(text()).toContain("not in your company's library yet");
  expect(text()).toContain('Sign in to GitHub first.');
  expect(text()).not.toContain('Join your company');

  await shown({ joined: false, company: 'other-profile' });
  expect(text()).toContain('Join your company');
  expect(text()).not.toContain('Start a library');

  await shown({ ...library, company: 'this-profile' });
  expect(text()).toContain('Your company put this profile in its library');
  expect(text()).not.toContain('Leave...');
});

test('a copy a session wrote is read before it is used', async () => {
  const { bridge, calls } = fakeBridge({
    'library status': () =>
      envelope({ ...library, drafts: [{ ...copy, used: false, unread: true }] }),
    'library diff': () => envelope(diff),
    'library change': () => envelope({}),
  });
  await renderWithMesa(<LibrarySettingsPanel />, bridge);
  expect(button('Propose to Lantern Cove')).toBeUndefined();
  await click(button('Read your version'));
  expect(text()).toContain('Add 0.5 m.<U+200B>');
  await click(button('Use it'));
  expect(last(calls, 'change')?.slice(-3)).toEqual(['--seen=seen-1', '--', 'tide-check']);
});

test('an invitation joins nothing before the person says so', async () => {
  const about = {
    joined: false,
    name: 'Lantern Cove',
    repository: 'github.com/lantern-cove/library',
    way: 'pull-requests',
    owner: null,
    skills: ['tide-check'],
    means: 'Whoever may merge there sends instructions to the agents on this Mac.',
    from: 'cy',
  };
  const { bridge, calls } = fakeBridge({ 'library join': () => envelope(about) });
  let joined = false;
  await renderWithMesa(
    <JoinLibraryDialog
      invitation="mesa://library#abc"
      onCancel={() => {}}
      onJoined={() => {
        joined = true;
      }}
    />,
    bridge,
  );
  expect(last(calls, 'join')).not.toContain('--yes');
  expect(text()).toContain(about.means);
  expect(text()).toContain('The invitation says it is from cy. Mesa cannot check who sent it.');
  await click(button('Join'));
  expect(last(calls, 'join')).toContain('--yes');
  expect(joined).toBe(true);
});

test('an invitation that replaces an owner is not taken here', async () => {
  const { bridge } = fakeBridge({
    'library join': () =>
      envelope({
        joined: false,
        name: 'Lantern Cove',
        repository: 'github.com/lantern-cove/library',
        way: 'signed',
        owner: 'eve',
        skills: [],
        means: 'Its approvers send instructions.',
        from: null,
        replaces: { name: 'Lantern Cove', owner: 'ada' },
      }),
  });
  await renderWithMesa(
    <JoinLibraryDialog invitation="mesa://library#abc" onCancel={() => {}} onJoined={() => {}} />,
    bridge,
  );
  expect(text()).toContain('This replaces the owner of Lantern Cove');
  expect((button('Join') as HTMLButtonElement).disabled).toBe(true);
});

test('a library that moved shows the old and the new place, and is taken by the new one', async () => {
  const moves = {
    from: 'github.com/lantern-cove/library',
    to: 'bitbucket.org/lantern-cove/library',
  };
  const { bridge, calls } = fakeBridge({
    'library join': () =>
      envelope({
        joined: false,
        name: 'Lantern Cove',
        repository: moves.to,
        way: 'pull-requests',
        owner: null,
        skills: ['tide-check'],
        means: 'Whoever may merge there sends instructions.',
        from: null,
        moves,
      }),
  });
  await renderWithMesa(
    <JoinLibraryDialog invitation="mesa://library#abc" onCancel={() => {}} onJoined={() => {}} />,
    bridge,
  );
  expect(text()).toContain("Did Lantern Cove's library move?");
  expect(text()).toContain(moves.from);
  expect(text()).toContain('could copy it');
  expect(last(calls, 'join')).not.toContain(`--new-place=${moves.to}`);
  await click(button('Use the new place'));
  expect(last(calls, 'join')).toContain(`--new-place=${moves.to}`);
});
