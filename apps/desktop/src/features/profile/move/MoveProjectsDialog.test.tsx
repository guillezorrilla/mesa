// @vitest-environment happy-dom
import type { MovePlan, ProjectMove } from '@mesa/core';
import { act } from 'react';
import { expect, test } from 'vitest';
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
    asks: taken ? [] : [{ ...NOTE, why: 'it names my-app' }],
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
  } = {},
) {
  const finished = () => calls.some((args) => args.includes('finish'));
  const { bridge, calls } = fakeBridge({
    projects: () =>
      envelope(PROJECTS.filter((project) => !(finished() && project.name === more.gone))),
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
    'profile move': (args) => (args.includes('--yes') && more.copy?.()) || envelope(planned(args)),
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
  for (let tries = 0; tries < 150; tries++) {
    await act(async () => new Promise((done) => setTimeout(done, 20)));
    const next = document.querySelector<HTMLButtonElement>(
      '[data-testid="move-next"], [data-testid="move-copy"]',
    );
    if (next && !next.disabled) return;
  }
  throw new Error('the plan was not read');
};
const byId = (id: string) => document.getElementById(id) ?? undefined;
const words = () => document.body.textContent ?? '';
const enabled = (button: HTMLElement | undefined) => !(button as HTMLButtonElement).disabled;

test('Select all takes every project, and the vault is out of sight when there is nothing to choose', async () => {
  const { one, calls } = await render();
  expect(enabled(one('move-next'))).toBe(false);
  await click(byId('move-all'));
  await settled();
  expect(
    calls
      .filter((args) => args[2] === 'move')
      .at(-1)
      ?.slice(-PROJECTS.length),
  ).toEqual(PROJECTS.map((project) => project.name));
  expect(one('move-vault-choice')).toBeUndefined();
  expect(enabled(one('move-next'))).toBe(true);
  await click(byId('move-all'));
  expect(enabled(one('move-next'))).toBe(false);
});

test('a shared vault offers a new one, warns for a company, and never keeps Copy everything', async () => {
  const { one, runs } = await render({ chosen: first, folder: '/h/Notes' });
  await choose(byId('move-to'), 'work');
  await settled();
  expect((byId('move-vault') as HTMLInputElement).value).toBe('/h/Documents/Mesa-work');
  expect(words()).toContain('uses the vault of default now');
  expect(one('move-vault-company')?.textContent).toContain('personal notes');
  expect(byId('move-vault-chosen')?.getAttribute('aria-checked')).toBe('true');
  await click(document.querySelector<HTMLElement>('[aria-label^="Choose where"]') ?? undefined);
  await click(byId('move-vault-whole'));
  await settled();
  await click(one('move-next'));
  await settled();
  expect(one('move-company')?.textContent).toContain('your personal notes go into a work profile');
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
  await render({ chosen: first });
  await choose(byId('move-to'), 'work');
  await settled();
  await click(byId('move-vault-whole'));
  await choose(byId('move-to'), '');
  await fill('move-new-profile', 'Work');
  expect(words()).toContain('A profile named work already exists');
  await fill('move-new-profile', 'Client Work');
  await settled();
  expect((byId('move-vault') as HTMLInputElement).value).toBe('/h/Documents/Mesa-client-work');
  expect(byId('move-vault-chosen')?.getAttribute('aria-checked')).toBe('true');
});

test('what is unclear stays unless taken, and the original goes only on a yes of its own', async () => {
  const { one, runs, said } = await render({ chosen: first, gone: first });
  await settled();
  await click(one('move-next'));
  await settled();
  const take = () =>
    [...document.querySelectorAll<HTMLElement>('[role="radio"]')].find(
      (radio) => radio.textContent === 'Take along',
    );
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
  expect(one('move-ask-finish')?.textContent).toContain('The old vault stays');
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
});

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
    },
    {
      id: 'cccc3333',
      to: 'studio',
      at: '',
      projects: [first],
      state: 'finished',
      wholeVault: false,
      take: [],
    },
  ] as ProjectMove[];
  const { one, runs, said } = await render({ moves });
  await click(one('move-open'));
  await click(one('move-finish'));
  expect(one('move-ask-finish')?.textContent).toContain('with every note in it');
  await click([...document.querySelectorAll('button')].find((b) => b.textContent === 'Back'));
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
  await fill('move-vault', 'Notes');
  expect(words()).toContain('Write the whole path');
  expect(enabled(one('move-next'))).toBe(false);
  await fill('move-vault', '/h/Notes');
  await settled();
  const pick = (label: string) =>
    [...document.querySelectorAll<HTMLElement>('[role="radio"]')].find(
      (radio) => radio.textContent === label,
    );
  await click(one('move-next'));
  await click(pick('Take along'));
  await settled();
  await click([...document.querySelectorAll('button')].find((b) => b.textContent === 'Back'));
  await settled();
  await click(one('move-next'));
  await settled();
  expect(pick('Take along')?.getAttribute('aria-checked')).toBe('true');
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
  await settled();
  await click(one('move-next'));
  await settled();
  await click(one('move-copy'));
  expect(document.querySelector('[role="alert"]')?.textContent).toBe('the disk is full');
  fails = false;
  await settled();
  await click(one('move-copy'));
  expect(runs()).toHaveLength(2);
  expect(one('move-keep')).toBeDefined();
});
