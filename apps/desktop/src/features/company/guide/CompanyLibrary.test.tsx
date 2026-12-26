// @vitest-environment happy-dom
import { act } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { button, click, envelope, fill } from '@/lib/testing';
import {
  by,
  fakeSetup,
  joinedAt,
  LINK,
  leaveOut,
  next,
  open,
  refusal,
  step,
  text,
} from './guideFixture';

/** What is asked a moment after the typing stops was answered. */
const settled = () => act(() => vi.advanceTimersByTimeAsync(450));
beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

const LOOK = {
  repository: 'lark/agent-skills',
  url: 'https://github.com/lark/agent-skills',
  host: 'GitHub',
  library: null,
  ready: [
    { name: 'tide-check', setup: false },
    { name: 'release-notes', setup: false },
  ],
  change: [{ name: 'deploy', setup: false, why: 'It runs a command as soon as it is opened.' }],
  inPlace: true,
  whyNot: null,
};

test('a new library says which account makes which repository before the press', async () => {
  let made = false;
  const cli = fakeSetup({
    'library status': () => (made ? joinedAt() : envelope({ joined: false })),
    'library start': (args) => {
      if (args.includes('--look'))
        return envelope({ host: 'GitHub', account: 'ines', repository: 'lark/mesa-library' });
      made = true;
      return envelope({ invitation: LINK });
    },
  });
  await open(cli);
  await click(by('step-library'));
  await click(by('choice-new'));
  await fill('company-company', 'lark');
  expect((by('step-next') as HTMLButtonElement).disabled).toBe(true);
  await settled();
  expect(text()).toContain('Your account ines makes the private repository lark/mesa-library.');
  expect(made).toBe(false);
  expect(by('step-next')?.textContent).toBe('Make lark/mesa-library');
  await next();
  expect(JSON.parse(cli.stdin[0] ?? '')).toEqual({ 'library.invitation': LINK });
  expect(text()).toContain('It is in lark/mesa-library, with 1 skill.');
  await next();
  expect(step()).toBe('rules');
});

test('skills that are there: looked at, then a pull request, and nothing before it is merged', async () => {
  let stage: 'none' | 'asked' | 'merged' = 'none';
  const cli = fakeSetup({
    'library look': () => envelope(LOOK),
    'library adopt': (args) => {
      const merged = args.includes('--merged');
      if (merged && stage === 'none') return refusal('no pull request');
      stage = merged ? 'merged' : 'asked';
      return envelope({ adopted: merged });
    },
    'library status': () =>
      stage === 'merged'
        ? joinedAt()
        : envelope({
            joined: false,
            ...(stage === 'asked' && {
              asked: {
                url: LOOK.url,
                repository: LOOK.repository,
                host: 'GitHub',
                number: 7,
                page: 'https://github.com/lark/agent-skills/pull/7',
                leavesOut: LOOK.change,
              },
            }),
          }),
  });
  await open(cli);
  await click(by('step-library'));
  await click(by('choice-have'));
  await fill('company-repository', 'lark/agent-skills');
  await next();
  expect(cli.ran('library', 'look')[0]?.at(-1)).toBe('github.com/lark/agent-skills');
  expect(text()).toContain('Mesa found 3 skills');
  expect(text()).toContain('It runs a command as soon as it is opened.');
  expect(by('step-next')?.textContent).toBe('Open a pull request');
  await next();
  expect(text()).toContain('One thing to merge on GitHub');
  expect(text()).toContain('Leaves out 1 skill until it is fixed');
  expect(cli.ran('company', 'set')).toEqual([]);
  await next();
  expect(cli.ran('company', 'set')).toHaveLength(1);
  expect(text()).toContain('Your shared library is ready');
});

test('a repository that cannot be the library is only offered as a copy', async () => {
  const setups = [{ name: 'tide-check', setup: true }];
  const cli = fakeSetup({
    'library look': () =>
      envelope({
        ...LOOK,
        ready: setups,
        change: [],
        inPlace: false,
        whyNot: 'Anyone can read it.',
      }),
    'library start': () => envelope({ invitation: LINK }),
  });
  await open(cli);
  await click(by('step-library'));
  await click(by('choice-have'));
  await fill('company-repository', LOOK.url);
  await next();
  expect(by('choice-same')).toBeUndefined();
  expect(text()).toContain('They cannot stay where they are: Anyone can read it.');
  await next();
  expect(cli.ran('library', 'start')[0]).toContain(`--from=${LOOK.url}`);
});

test('the library moves to the other host, and the setup hands out the new place', async () => {
  let moved = false;
  const cli = fakeSetup({
    'library status': () => joinedAt(moved ? 'Bitbucket' : 'GitHub'),
    'library move': (args) => {
      if (args.includes('--look')) return envelope({ account: 'ines', to: 'larkers/mesa-library' });
      moved = true;
      return envelope({ invitation: 'mesa://library#moved' });
    },
  });
  await open(cli);
  await click(by('step-library'));
  await click(by('library-move'));
  await fill('company-company', 'larkers');
  await settled();
  expect(moved).toBe(false);
  await next();
  expect(JSON.parse(cli.stdin[0] ?? '')).toEqual({ 'library.invitation': 'mesa://library#moved' });
  expect(text()).toContain('Your shared library is ready');
});

test('a library with signed approvals says why it stays, and offers no move', async () => {
  const cli = fakeSetup({ 'library status': () => joinedAt('GitHub', { way: 'signed' }) });
  await open(cli);
  await click(by('step-library'));
  expect(text()).toContain('So it cannot move to Bitbucket.');
  expect(by('library-move')).toBeUndefined();
});

/** The guide at its last step, with a library alone. */
async function atPeople(cli: ReturnType<typeof fakeSetup>) {
  await open(cli);
  await click(by('check-ask'));
  await click(by('check-strict'));
  await next();
  await next();
  await leaveOut('sign-in', 'record', 'server');
  await click(by('step-sharing'));
  await click(by('choice-anyone'));
  await next();
  await next();
  await click(by('step-people'));
}

test('at GitHub a name is found as it is typed, and an email says what it costs before it is sent', async () => {
  const people: object[] = [];
  const cli = fakeSetup({
    'library status': () => joinedAt(),
    'library access': () => envelope({ host: 'GitHub', page: '', organization: 'lark', people }),
    'library find-people': () =>
      envelope({ people: [{ who: 'team:tides', kind: 'team', name: 'Tides', detail: 'Team' }] }),
    'library give-access': (args) => {
      const who = args.at(-1) ?? '';
      if (who.includes('@') && !args.includes('--yes'))
        return envelope({ given: false, who, can: 'use', means: 'GitHub may charge.' });
      if (who.includes('@'))
        return refusal('Only an owner of lark on GitHub can invite.', { field: 'who' });
      people.push({ who, kind: 'team', name: 'Tides', detail: '', can: 'use', invited: false });
      return envelope({ given: true });
    },
  });
  await atPeople(cli);
  await fill('company-who', 'tid');
  await settled();
  await click(document.querySelector<HTMLElement>('[aria-label="Found"] button') ?? undefined);
  expect(document.querySelector('[aria-label="What Tides may do"]')).not.toBeNull();
  await fill('company-who', 'maya@lark.example');
  await click(by('access-add'));
  expect(text()).toContain('GitHub may charge.');
  expect(cli.ran('library', 'give-access').some((args) => args.includes('--yes'))).toBe(false);
  await click(by('access-invite'));
  expect(document.getElementById('company-who-said')?.textContent).toContain(
    'Only an owner of lark',
  );
  await click(by('company-copy'));
  await next();
  expect(step()).toBe('macs');
});

test('on a personal account the right to change is said, and given only once it is pressed', async () => {
  const people: object[] = [];
  const cli = fakeSetup({
    'library status': () => joinedAt(),
    'library access': () => envelope({ host: 'GitHub', page: '', organization: null, people }),
    'library find-people': () =>
      envelope({ people: [{ who: 'maya', kind: 'person', name: 'maya', detail: '' }] }),
    'library give-access': (args) => {
      if (!args.includes('--can=change'))
        return envelope({
          given: false,
          who: 'maya',
          can: 'change',
          means: 'Gets the right to change.',
        });
      people.push({
        who: 'maya',
        kind: 'person',
        name: 'maya',
        detail: '',
        can: 'change',
        invited: true,
      });
      return envelope({ given: true, warning: null });
    },
  });
  await atPeople(cli);
  await fill('company-who', 'maya');
  await settled();
  await click(by('access-add'));
  expect(text()).toContain('Gets the right to change.');
  expect(people).toHaveLength(0);
  await click(button('Invite with the right to change'));
  expect(text()).toContain('Invited. Can use it after accepting at GitHub.');
  expect(text()).not.toContain('Gets the right to change.');
  const may = document.querySelector('[aria-label="What maya may do"]');
  expect(may?.textContent).toBe('Can change itRemove');
});

test('what Bitbucket needs is said before anything is looked at or made', async () => {
  const cli = fakeSetup();
  await open(cli);
  await click(by('step-library'));
  expect(text()).not.toContain('Atlassian');
  await click(by('choice-Bitbucket'));
  expect(text()).toContain('twg setup bitbucket');
  expect(text()).toContain('one that has Bitbucket alone cannot sign in');
  expect(text()).not.toContain('nobody has tried it');
});

test('at Bitbucket the admin says that they added people before it is finished', async () => {
  const cli = fakeSetup({ 'library status': () => joinedAt('Bitbucket') }, 'Bitbucket');
  await atPeople(cli);
  await click(by('company-copy'));
  expect((by('step-next') as HTMLButtonElement).disabled).toBe(true);
  expect(text()).toContain('Add your people on Bitbucket to finish.');
  // Its page is not opened from a test.
  by('access-page')?.addEventListener('click', (event) => event.preventDefault());
  await click(by('access-page'));
  await click(by('access-added'));
  expect((by('step-next') as HTMLButtonElement).disabled).toBe(false);
  expect(button('Finish')).toBeDefined();
});
