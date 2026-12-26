// @vitest-environment happy-dom
import type { MovePlan, ProjectMove } from '@mesa/core';
import { act } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import {
  choose,
  click,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  fill,
  PROJECTS,
  profileRow,
  radio,
  renderWithMesa,
} from '@/lib/testing';
import { MoveProjectsDialog } from './MoveProjectsDialog';

const [first, second] = PROJECTS.map((project) => project.name);
const NOTE = { key: 'note:wiki/Plan.md', kind: 'note', id: 'wiki/Plan.md', title: 'wiki/Plan.md' };

/** Answers as the CLI does: work shares the vault, studio has its own; work is collected. */
function planned(args: string[]): MovePlan {
  const flag = (name: string) => {
    const found = args.find((arg) => arg.startsWith(`--${name}=`));
    return found?.slice(name.length + 3);
  };
  const to = flag('to') ?? '';
  const taken = args.includes(`--take=${NOTE.key}`);
  const own = to === 'studio';
  return {
    from: 'default',
    to: {
      profile: to,
      vault: flag('vault') ?? `/h/Documents/Mesa-${to}`,
      new: !own && to !== 'work',
      vaultFor: own ? null : to === 'work' ? 'shared' : 'new',
      sharesWith: to === 'work' ? 'default' : null,
    },
    projects: args.slice(args.indexOf('--') + 1),
    wholeVault: args.includes('--whole-vault'),
    goes: taken ? [{ ...NOTE, there: false }] : [],
    asks: taken ? [] : [{ ...NOTE, why: 'it also mentions my-app' }],
    stays: [],
    running: [],
    clashes: [],
    connect: ['slack'],
    company: { sends: to === 'work' ? 'https://log.example' : null, refused: [], locked: [] },
    notes: [],
    move: args.includes('--yes') ? 'aaaa1111' : null,
    copied: args.includes('--yes'),
  };
}

async function render(
  more: {
    chosen?: string;
    gone?: string;
    moves?: ProjectMove[];
    folder?: string;
    copy?: () => unknown;
    use?: () => unknown;
    plan?: Partial<MovePlan>;
    unread?: () => boolean;
  } = {},
) {
  const finished = () => calls.some((args) => args.includes('finish'));
  const { bridge, calls } = fakeBridge({
    projects: () =>
      more.unread?.()
        ? failure('the list is damaged')
        : envelope(PROJECTS.filter((project) => !(finished() && project.name === more.gone))),
    'profile use': () => more.use?.() ?? envelope({}),
    'profile list': () =>
      envelope([
        profileRow('default', { current: true, app: true }),
        profileRow('studio'),
        profileRow('work'),
      ]),
    'profile moves': (args) =>
      envelope(
        args.includes('finish') || args.includes('undo')
          ? { move: args.at(-1), removed: 4, stays: [] }
          : (more.moves ?? []),
      ),
    'profile move': (args) =>
      (args.includes('--yes') && more.copy?.()) || envelope({ ...planned(args), ...more.plan }),
  });
  const said: string[] = [];
  const byTestId = await renderWithMesa(
    <MoveProjectsDialog
      chosen={more.chosen}
      onRemoved={() => said.push('removed')}
      onClose={() => said.push('closed')}
    />,
    bridge,
    fakePlatform({ folder: more.folder ?? null }),
  );
  const one = (id: string) => byTestId(id)[0];
  const runs = () => calls.filter((args) => args[1] === 'profile' && args.includes('--yes'));
  return { one, runs, calls, said };
}
/** The plan of what is chosen now is read: the button that goes on is on again. */
const settled = async () => {
  await act(() => vi.advanceTimersByTimeAsync(250));
  const next = document.querySelector<HTMLButtonElement>(
    '[data-testid="move-next"], [data-testid="move-copy"]',
  );
  if (!next || next.disabled) throw new Error('the plan was not read');
};
const byId = (id: string) => document.getElementById(id) ?? undefined;
/** Studio is chosen, and what goes there is on screen. */
const toCheck = async (one: (id: string) => HTMLElement | undefined) => {
  await choose(byId('move-to'), 'studio');
  await settled();
  await click(one('move-next'));
  await settled();
};
const words = () => document.body.textContent ?? '';
const enabled = (button: HTMLElement | undefined) => !(button as HTMLButtonElement).disabled;

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

test('Select all takes every project, and the vault is out of sight when there is nothing to choose', async () => {
  const { one, calls } = await render();
  expect(enabled(one('move-next'))).toBe(false);
  await click(byId('move-project-all'));
  // With two profiles to go to, none is chosen for the person.
  expect(enabled(one('move-next'))).toBe(false);
  await choose(byId('move-to'), 'studio');
  await settled();
  expect(
    calls
      .filter((args) => args[2] === 'move')
      .at(-1)
      ?.slice(-PROJECTS.length),
  ).toEqual(PROJECTS.map((project) => project.name));
  expect(one('move-vault-choice')).toBeUndefined();
  expect(enabled(one('move-next'))).toBe(true);
  await click(byId('move-project-all'));
  expect(enabled(one('move-next'))).toBe(false);
});

test('a shared vault offers a new one, warns for a company, and never keeps Copy everything', async () => {
  const { one, runs } = await render({ chosen: first, folder: '/h/Notes' });
  await choose(byId('move-to'), 'work');
  await settled();
  // The end of the path is enough to know it by; the field is behind Change.
  expect(one('move-vault-place')?.textContent).toBe('Documents/Mesa-work');
  expect(words()).toContain("used this profile's vault until now");
  expect(one('move-vault-company')).toBeUndefined();
  expect(radio('Only these projects')?.getAttribute('aria-checked')).toBe('true');
  await click(one('move-vault-change'));
  expect((byId('move-vault') as HTMLInputElement).value).toBe('/h/Documents/Mesa-work');
  await click(document.querySelector<HTMLElement>('[aria-label^="Choose where"]') ?? undefined);
  await click(radio('Copy everything'));
  expect(one('move-vault-whole')?.textContent).toContain('personal ones too');
  expect(one('move-vault-company')?.textContent).toContain('personal notes would be kept there');
  await settled();
  await click(one('move-next'));
  await settled();
  const more = one('move-company')?.querySelector('details');
  expect(more?.open).toBe(false);
  expect(more?.textContent).toContain('sessions with their folder and branch');
  more?.remove();
  expect([...(one('move-company')?.children ?? [])].map((line) => line.textContent)).toEqual([
    'Your company sees the activity in work from now on.',
    'Never what you and your agents say, or what your notes say.',
    'Older activity is not sent, unless you send it.',
    'Your personal notes are copied there too. Mesa does not send them to your company.',
  ]);
  await click(one('move-copy'));
  expect(runs()).toEqual([
    [
      '--json',
      'profile',
      'move',
      '--yes',
      '--to=work',
      '--vault=/h/Notes/Mesa-work',
      '--whole-vault',
      '--',
      first,
    ],
  ]);
});

test('another target starts with the chosen notes alone', async () => {
  const { one } = await render({ chosen: first });
  await choose(byId('move-to'), 'work');
  await settled();
  await click(radio('Copy everything'));
  await choose(byId('move-to'), '');
  await fill('move-new-profile', 'Work');
  expect(words()).toContain('A profile named work already exists');
  await fill('move-new-profile', 'Client Work');
  await settled();
  expect(one('move-vault-place')?.textContent).toBe('Documents/Mesa-client-work');
  expect(radio('Only these projects')?.getAttribute('aria-checked')).toBe('true');
});

test('what is unclear stays unless taken, and the original goes only on a yes of its own', async () => {
  const { one, runs, calls, said } = await render({ chosen: first, gone: first });
  await toCheck(one);
  const take = () => byId(`move-take-${NOTE.key}`);
  expect(take()?.getAttribute('aria-checked')).toBe('false');
  await click(take());
  expect(enabled(one('move-copy'))).toBe(false);
  await settled();
  // It is no question any more, and can still be left.
  expect(take()?.getAttribute('aria-checked')).toBe('true');
  await click(one('move-copy'));
  expect(runs().at(-1)).toContain(`--take=${NOTE.key}`);
  expect(one('move-keep')?.textContent).toBe('Keep both');
  await click(one('move-finish'));
  expect(one('move-ask-finish')?.textContent).toContain('leave the old vault too');
  expect(runs()).toHaveLength(1);
  await click(one('move-end'));
  expect(runs().at(-1)).toEqual([
    '--json',
    'profile',
    'moves',
    'finish',
    '--yes',
    '--',
    'aaaa1111',
  ]);
  expect(said).toEqual([]);
  await click(one('move-keep'));
  expect(said).toEqual(['removed', 'closed']);
  // The sidebar's count of them is read again.
  expect(calls.filter((args) => args.includes('--archived'))).toHaveLength(2);
});

test.each(['copied', 'copying'])(
  'a copy (%s) that was only partly undone says what is left there and why',
  async (state) => {
    const stays = [{ key: 'note:a.md', title: 'Lamp oil', why: 'it changed in studio since' }];
    const moves = [
      {
        id: 'eeee5555',
        to: 'studio',
        at: '',
        projects: [first],
        state,
        wholeVault: false,
        take: [],
        left: { how: 'undo', stays },
      },
    ] as ProjectMove[];
    const { one, runs, said } = await render({ moves });
    expect(words()).toContain('Part of it is still in studio');
    expect(words()).toContain('Lamp oilIt changed in studio since');
    expect(words()).not.toContain('The originals are still here');
    // It goes on with the undo alone: with the copy half gone, no other choice is right.
    await click(one('move-open'));
    await click(one('move-end'));
    expect(runs().at(-1)).toEqual(expect.arrayContaining(['undo', 'eeee5555']));
    await click(one('move-keep'));
    expect(said).toEqual(['closed']);
  },
);

test('Keep both leaves everything, and a later visit can still decide', async () => {
  const moves = [
    {
      id: 'bbbb2222',
      to: 'studio',
      at: '',
      projects: [second],
      state: 'copied',
      wholeVault: true,
      take: [],
      left: null,
    },
    {
      id: 'cccc3333',
      to: 'studio',
      at: '',
      projects: [first],
      state: 'finished',
      wholeVault: false,
      take: [],
      left: null,
    },
  ] as ProjectMove[];
  const { one, runs, said } = await render({ moves });
  await click(one('move-open'));
  await click(one('move-finish'));
  expect(one('move-ask-finish')?.textContent).toContain('with every note in it');
  await click([...document.querySelectorAll('button')].find((b) => b.textContent === 'Cancel'));
  expect(said).toEqual([]);
  await click(one('move-undo'));
  await click(one('move-end'));
  expect(runs().at(-1)).toContain('undo');
  await click(one('move-keep'));
  expect(said).toEqual(['closed']);
});

test('a path that is not whole keeps its field, and what was taken stays in the list', async () => {
  const { one } = await render({ chosen: first });
  await choose(byId('move-to'), 'work');
  await settled();
  await click(one('move-vault-change'));
  await fill('move-vault', 'Notes');
  expect(words()).toContain('Write the whole path');
  expect(enabled(one('move-next'))).toBe(false);
  await fill('move-vault', '/h/Notes');
  await settled();
  const take = () => byId(`move-take-${NOTE.key}`);
  await click(one('move-next'));
  await click(take());
  await settled();
  await click([...document.querySelectorAll('button')].find((b) => b.textContent === 'Back'));
  await settled();
  await click(one('move-next'));
  await settled();
  expect(take()?.getAttribute('aria-checked')).toBe('true');
});

test('one unclear thing has no tick for all, and the last step opens the profile', async () => {
  const { one, runs, calls, said } = await render({ chosen: first });
  await toCheck(one);
  expect(one('move-summary')?.textContent).toContain('will be copied');
  expect(words()).toContain('Note: it also mentions my-app');
  // A single thing to decide needs no tick for all.
  expect(byId('move-take-all')).toBeUndefined();
  await click(one('move-copy'));
  await click(one('move-open-profile'));
  expect(calls.at(-1)).toEqual(expect.arrayContaining(['profile', 'use', 'studio']));
  expect(runs()).toHaveLength(1);
  expect(said).toEqual(['closed']);
});

test('a move that was cut off goes on with what was chosen', async () => {
  const moves = [
    {
      id: 'dddd4444',
      to: 'studio',
      at: '',
      projects: [second],
      state: 'copying',
      wholeVault: false,
      take: [NOTE.key],
      left: null,
    },
  ] as ProjectMove[];
  const { one, runs, said } = await render({ moves, chosen: first });
  await click(one('move-open'));
  await settled();
  await click(one('move-next'));
  await settled();
  await click(one('move-copy'));
  expect(runs().at(-1)?.slice(3)).toEqual([
    '--yes',
    '--to=studio',
    `--take=${NOTE.key}`,
    '--',
    second,
  ]);
  // The project it was opened on is no part of that move, so it is not gone.
  await click(one('move-finish'));
  await click(one('move-end'));
  await click(one('move-keep'));
  expect(said).toEqual(['closed']);
});

test('a copy that fails says why and can be tried again', async () => {
  let fails = true;
  const { one, runs } = await render({
    chosen: first,
    copy: () => (fails ? failure('the disk is full') : undefined),
  });
  await toCheck(one);
  await click(one('move-copy'));
  expect(document.querySelector('[role="alert"]')?.textContent).toBe('the disk is full');
  fails = false;
  await settled();
  await click(one('move-copy'));
  expect(runs()).toHaveLength(2);
  expect(one('move-keep')).toBeDefined();
});

test('a profile that does not open leaves the last step where it is', async () => {
  const { one, said } = await render({ chosen: first, use: () => failure('it is locked') });
  await toCheck(one);
  await click(one('move-copy'));
  await click(one('move-open-profile'));
  expect(said).toEqual([]);
  expect(one('move-finish')).toBeDefined();
});

test('projects that cannot be read are said, and can be read again', async () => {
  let unread = true;
  await render({ unread: () => unread });
  expect(words()).toContain('the list is damaged');
  unread = false;
  const retry = [...document.querySelectorAll('button')].find((own) =>
    own.textContent?.includes('Try again'),
  );
  await click(retry);
  expect(byId('move-project-all')).toBeDefined();
});

test('what still runs, what is there already and what the company rules out is named before the copy', async () => {
  const unit = (kind: string, title: string) => ({
    kind,
    title,
    key: `${kind}:${title}`,
    id: title,
  });
  const { one } = await render({
    chosen: first,
    plan: {
      running: [unit('session', 'Still trimming')],
      clashes: [{ ...unit('note', 'Tide tables'), why: 'it is there already' }],
      company: {
        sends: null,
        refused: [{ key: `project:${first}`, why: 'the agent codex is not allowed there' }],
        locked: [],
      },
    },
  });
  await toCheck(one);
  expect(words()).toContain('The agent codex is not allowed there');
  await click(
    [...document.querySelectorAll('button')].find((own) =>
      own.textContent?.includes('What stays here'),
    ),
  );
  expect(words()).toContain('Still trimming');
  expect(words()).toContain('Tide tables');
});
