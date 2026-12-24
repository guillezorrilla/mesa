// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import {
  appearanceConfig,
  button,
  click,
  envelope,
  fakeBridge,
  fakePlatform,
  fill,
  radio,
  renderWithMesa,
  toastTexts,
} from '@/lib/testing';
import { GitTab } from '../GitTab';

const checkout = { project: 'lantern-cove', path: '/h/src/lantern-cove', registered: true };
const commit = (letter: string, parent?: string) => ({
  oid: letter.repeat(40),
  subject: `Commit ${letter}`,
  author: 'Robin',
  authoredAt: '2026-09-27T12:00:00Z',
  parents: parent ? [parent.repeat(40)] : [],
  refs: [],
});
const history = (answers: Parameters<typeof fakeBridge>[0] = {}, reviewed = false) =>
  fakeBridge({
    config: appearanceConfig({}),
    'git status': () => envelope({ checkout, branch: 'main', changes: [] }),
    'git diff': () => envelope({ checkout, staged: false, patch: '', rows: [] }),
    'git branches': () =>
      envelope({ checkout, branches: [{ name: 'main', oid: 'c', current: true }], remotes: [] }),
    'git graph': (args) => {
      const older = args.includes('--skip');
      const commits = older
        ? [commit('b', 'a'), commit('a')]
        : [commit('c', 'b'), commit('b', 'a')];
      return envelope({
        checkout,
        rows: commits.map((each) => ({ graph: '* ', commit: each })),
        commits: commits.length,
        more: !older,
        reviewed,
      });
    },
    'git compare': (args) =>
      envelope({ checkout, base: args.at(-2), head: args.at(-1), behind: 0, ahead: 1, rows: [] }),
    'worktrees list': () => envelope([]),
    ...answers,
  });
const listed = () =>
  [...document.querySelectorAll('[aria-label="Commits"] li')].map(
    (row) => /Commit \w/.exec(row.textContent ?? '')?.[0],
  );
const menuOf = async (letter: string) => {
  await click(
    document.querySelector<HTMLElement>(`[aria-label="Actions on ${letter.repeat(7)}"]`) ??
      undefined,
  );
  return [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')];
};
const open = async (bridge: ReturnType<typeof fakeBridge>['bridge'], platform = fakePlatform()) => {
  const byTestId = await renderWithMesa(<GitTab project="lantern-cove" />, bridge, platform);
  await click(radio('History'));
  return byTestId;
};

beforeEach(() => {
  localStorage.clear();
  // What is on the page is near at once.
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(private readonly tell: (entries: { isIntersecting: boolean }[]) => void) {}
      observe() {
        this.tell([{ isIntersecting: true }]);
      }
      disconnect() {}
    },
  );
});
afterEach(() => vi.unstubAllGlobals());

test('the end of the graph reads the next page, and a commit both pages hold shows once', async () => {
  const { bridge, calls } = history();
  await open(bridge);
  expect(listed()).toEqual(['Commit c', 'Commit b', 'Commit a']);
  expect(calls).toContainEqual(['--json', 'git', 'graph', '--skip', '2', '--', 'lantern-cove']);
  // The first commit has no parent: it is compared with the start.
  await click(
    [...document.querySelectorAll<HTMLElement>('[aria-label="Commits"] li button')].find((row) =>
      row.textContent?.includes('Commit a'),
    ),
  );
  expect(calls).toContainEqual(expect.arrayContaining(['compare', ':root', 'a'.repeat(40)]));
});

test('a search lists what git log finds, its words one argument', async () => {
  const { bridge, calls } = history({
    'git log': () => envelope({ checkout, commits: [commit('b', 'a')], more: false }),
  });
  await open(bridge);
  await fill(document.querySelector<HTMLInputElement>('[aria-label="Search history"]'), '-x; tide');
  await vi.waitFor(() => expect(listed()).toEqual(['Commit b']));
  expect(calls).toContainEqual(['--json', 'git', 'log', '--search=-x; tide', '--', 'lantern-cove']);
});

test('Revert asks once, saying what it will do, and a conflict goes back to Changes', async () => {
  let conflicts = false;
  const { bridge, calls } = history({
    'git revert': () => envelope({ checkout, action: 'revert', commit: 'b', head: 'd', conflicts }),
  });
  const byTestId = await open(bridge);
  await click((await menuOf('b')).find((item) => item.textContent?.trim() === 'Revert'));
  expect(calls.some((args) => args[2] === 'revert')).toBe(false);
  const dialog = byTestId('git-commit-action-dialog')[0];
  expect(dialog?.textContent).toContain('Adds a new commit to main that undoes this one');
  await click(byTestId('confirm-git-commit-action')[0]);
  expect(calls).toContainEqual(['--json', 'git', 'revert', '--', 'lantern-cove', 'b'.repeat(40)]);
  expect(toastTexts(byTestId)).toContain('Reverted bbbbbbb');

  conflicts = true;
  await click((await menuOf('b')).find((item) => item.textContent?.trim() === 'Revert'));
  await click(byTestId('confirm-git-commit-action')[0]);
  expect(radio('Changes')?.getAttribute('aria-checked')).toBe('true');
});

test("a review session's checkout offers only a commit's hash", async () => {
  const { bridge } = history({}, true);
  const platform = fakePlatform();
  await open(bridge, platform);
  expect(button('Cherry-pick')).toBeUndefined();
  const items = await menuOf('b');
  expect(items.map((item) => item.textContent?.trim())).toEqual(['Copy hash']);
  await click(items[0]);
  expect(platform.pasteboard).toEqual(['b'.repeat(40)]);
});

test("a file's history shows each commit's change of it alone, by both its names at a rename", async () => {
  const log = (letter: string, path: string, parent?: string) => ({
    ...commit(letter, parent),
    path,
  });
  const { bridge, calls } = history({
    'git log': () =>
      envelope({
        checkout,
        commits: [log('c', 'cove.md', 'b'), log('b', 'cove.md', 'a'), log('a', 'reef.md')],
        more: false,
      }),
  });
  await renderWithMesa(<GitTab project="lantern-cove" at={{ path: 'cove.md' }} />, bridge);
  expect(listed()).toEqual(['Commit c', 'Commit b', 'Commit a']);
  const compared = () => calls.filter((args) => args.includes('compare')).at(-1);
  expect(compared()?.slice(-3)).toEqual(['b'.repeat(40), 'c'.repeat(40), 'cove.md']);
  await click(
    [...document.querySelectorAll<HTMLElement>('[aria-label="Commits"] button')].find((row) =>
      row.textContent?.includes('Commit b'),
    ),
  );
  expect(compared()?.slice(-3)).toEqual(['b'.repeat(40), 'cove.md', 'reef.md']);
  // Every commit again, the one picked staying, now with all it changed.
  await click(document.querySelector<HTMLElement>('[aria-label="Show all commits"]') ?? undefined);
  expect(compared()?.at(-1)).toBe('b'.repeat(40));
});
