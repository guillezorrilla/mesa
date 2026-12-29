// @vitest-environment happy-dom
import { act } from 'react';
import { expect, test } from 'vitest';
import {
  appearanceConfig,
  click,
  deferred,
  diffMeta,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  fill,
  press,
  radio,
  renderWithMesa,
  toastTexts,
} from '@/lib/testing';
import { NavigateContext } from '@/lib/window/useNavigate';
import { GitTab } from './GitTab';

const checkout = { project: 'lantern-cove', path: '/h/src/lantern-cove', registered: true };
const commit = {
  oid: 'b'.repeat(40),
  subject: 'Feature commit',
  author: 'Test',
  authoredAt: '2026-09-27T12:00:00Z',
  parents: ['a'.repeat(40)],
  refs: ['HEAD -> main', 'origin/main'],
};
const bridge = () =>
  fakeBridge({
    config: appearanceConfig({ diffFontSize: 17, fileTreeFontSize: 11 }),
    'git status': () =>
      envelope({
        checkout,
        branch: 'main',
        changes: [{ path: 'docs/changed.txt', index: ' ', workingTree: 'M' }],
      }),
    'git diff': () =>
      envelope({
        checkout,
        staged: false,
        path: 'docs/changed.txt',
        patch: '@@ -1 +1 @@\n-old\n+new\n',
        rows: [
          diffMeta('diff --git a/docs/changed.txt b/docs/changed.txt'),
          { kind: 'change', left: 'old', right: 'new', oldLine: 1, newLine: 1 },
        ],
      }),
    'git branches': () =>
      envelope({ checkout, branches: [{ name: 'main', oid: 'a', current: true }] }),
    'git graph': () => envelope({ checkout, rows: [{ graph: '* ', commit }], commits: 1 }),
    'git compare': () =>
      envelope({
        checkout,
        base: 'a'.repeat(40),
        head: commit.oid,
        behind: 0,
        ahead: 1,
        patch: 'diff --git a/src/feature.ts b/src/feature.ts\n@@ -0,0 +1 @@\n+feature\n',
        rows: [
          { kind: 'meta', left: 'diff --git a/src/feature.ts b/src/feature.ts', right: '' },
          { kind: 'meta', left: '@@ -0,0 +1 @@', right: '' },
          { kind: 'change', left: '', right: 'feature', newLine: 1 },
        ],
      }),
    'worktrees list': () => envelope([]),
  }).bridge;
const commitRow = () =>
  document.querySelector<HTMLButtonElement>('[aria-label="Commits"] button') ?? undefined;
const button = (label: string) =>
  [...document.querySelectorAll<HTMLButtonElement>('button')].find(
    (each) => each.textContent?.trim() === label || each.getAttribute('aria-label') === label,
  );

test('the checkout waits for the branch lookup and opens its existing pull request at Checks', async () => {
  const checks = deferred();
  const { bridge, calls } = fakeBridge({
    'git status': () => envelope({ checkout, branch: 'feat/tide', changes: [] }),
    'git branches': () => envelope({ checkout, branches: [], default: 'origin/main' }),
    'prs checks': () => checks.promise,
  });
  const views: unknown[] = [];
  await renderWithMesa(
    <NavigateContext value={(view) => views.push(view)}>
      <GitTab project="lantern-cove" />
    </NavigateContext>,
    bridge,
  );
  expect(calls).toContainEqual([
    '--json',
    'prs',
    'checks',
    '--branch=feat/tide',
    '--',
    'lantern-cove',
  ]);
  expect(button('Create PR')?.disabled).toBe(true);
  await act(async () =>
    checks.resolve(envelope({ pr: { number: 14, state: 'open' }, state: 'passing' })),
  );
  expect(button('Create PR')).toBeUndefined();
  await click(button('#14'));
  expect(views).toEqual([{ kind: 'pr', project: 'lantern-cove', number: 14, at: 'checks' }]);
});

test('the diff, both layouts, and the change list use the profile diff and tree sizes', async () => {
  const byTestId = await renderWithMesa(<GitTab project="lantern-cove" />, bridge());
  expect(byTestId('git-side-diff')[0]?.style.fontSize).toBe('17px');
  await click(button('How the diff looks'));
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="menuitemcheckbox"]')].find(
      (item) => item.textContent === 'Side by side',
    ),
  );
  expect(byTestId('git-inline-diff')[0]?.style.fontSize).toBe('17px');
  const row = document.querySelector<HTMLElement>('[title="docs/changed.txt"]');
  expect(row && getComputedStyle(row).fontSize).toBe('11px');
});

test('the change list and the history resize, each keeping its own width', async () => {
  localStorage.clear();
  await renderWithMesa(<GitTab project="lantern-cove" />, bridge());
  const handle = (label: string) => document.querySelector<HTMLElement>(`[aria-label="${label}"]`);
  await press(handle('Resize Git changes list'), 'ArrowRight');
  await click(radio('History'));
  await press(handle('Resize Git history list'), 'ArrowLeft');
  expect(localStorage.getItem('mesa.git-changes.list.width')).toBe('304');
  expect(localStorage.getItem('mesa.git-history.list.width')).toBe('424');
});

test('a commit of the history shows its changes at the profile diff size', async () => {
  const byTestId = await renderWithMesa(<GitTab project="lantern-cove" />, bridge());
  await click(radio('History'));
  expect(document.querySelector('[aria-label="Git graph"] svg circle')).not.toBeNull();
  expect(document.querySelector('[aria-label="Commits"]')?.textContent).toContain('origin/main');
  await click(commitRow());
  const panel = document.querySelector('[aria-label="Git comparison"]');
  expect(panel?.textContent).toContain('feature.ts');
  expect(panel?.textContent).toContain('1 file changed');
  expect(byTestId('git-side-diff')[0]?.style.fontSize).toBe('17px');
});

test('two refs compare from the history toolbar', async () => {
  await renderWithMesa(<GitTab project="lantern-cove" />, bridge());
  await click(radio('History'));
  await click(button('Compare refs'));
  const base = document.querySelector<HTMLInputElement>('[aria-label="Compare base"]');
  const head = document.querySelector<HTMLInputElement>('[aria-label="Compare head"]');
  await act(async () => {
    for (const [field, value] of [
      [base, 'main'],
      [head, commit.oid],
    ] as const) {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(field, value);
      field?.dispatchEvent(new Event('input', { bubbles: true }));
    }
  });
  await click(button('Compare'));
  const panel = document.querySelector('[aria-label="Git comparison"]');
  expect(panel?.textContent).toContain('0 behind, 1 ahead');
  expect(panel?.textContent).toContain('feature');
});

/** A checkout with one staged change, and `message` as what `mesa git message` answers. */
const staged = (message: () => unknown) =>
  fakeBridge({
    config: appearanceConfig({}),
    'git status': () =>
      envelope({
        checkout,
        branch: 'main',
        changes: [{ path: 'docs/tides.md', index: 'A', workingTree: ' ' }],
      }),
    'git diff': () =>
      envelope({ checkout, staged: true, path: 'docs/tides.md', patch: '', rows: [] }),
    'git message': message,
    'git branches': () => envelope({ checkout, branches: [], remotes: [] }),
    'git commit': () => envelope({ result: { checkout, oid: 'c'.repeat(40), summary: 'x' } }),
    'worktrees list': () => envelope([]),
  });
const commitButton = () => button('Commit 1 file');
const box = () => document.querySelector<HTMLTextAreaElement>('[aria-label="Commit message"]');
const generated = (message: string) =>
  envelope({ message, run: { session: 'aaaaaaaa', durationMs: 900 } });

test('Generate fills an empty message from mesa git message, spinning with Commit off while it runs', async () => {
  const answer = deferred();
  const { bridge, calls } = staged(() => answer.promise);
  await renderWithMesa(<GitTab project="lantern-cove" />, bridge);
  const generate = button('Write it for me');
  expect(generate?.disabled).toBe(false);
  await click(generate);
  expect(calls).toContainEqual(['--json', 'git', 'message', '--', 'lantern-cove']);
  expect(generate?.getAttribute('aria-busy')).toBe('true');
  expect(generate?.className).toContain('animate-spin');
  await fill(box(), 'typed');
  expect(commitButton()?.disabled).toBe(true);
  await fill(box(), '');
  await act(async () => answer.resolve(generated('Add the tide table')));
  expect(box()?.value).toBe('Add the tide table');
  expect(commitButton()?.disabled).toBe(false);
});

test('Generate replaces a typed message only once confirmed, and a failed run says why', async () => {
  let reply: () => unknown = () => generated('Add the tide table');
  const { bridge } = staged(() => reply());
  const byTestId = await renderWithMesa(<GitTab project="lantern-cove" />, bridge);
  await fill(box(), 'my words');
  await click(button('Write it for me'));
  expect(box()?.value).toBe('my words');
  await click(button('Cancel'));
  expect(box()?.value).toBe('my words');
  await click(button('Write it for me'));
  await click(byTestId('replace-commit-message-submit')[0]);
  expect(box()?.value).toBe('Add the tide table');
  reply = () =>
    failure('the git-text run bbbbbbbb wrote no text: claude exited with status 1', 'internal');
  await click(button('Write it for me'));
  expect(toastTexts(byTestId)).toContain(
    'the git-text run bbbbbbbb wrote no text: claude exited with status 1',
  );
  expect(box()?.value).toBe('Add the tide table');
});

test('Generate is off while nothing is staged', async () => {
  await renderWithMesa(<GitTab project="lantern-cove" />, bridge());
  expect(button('Write it for me')?.disabled).toBe(true);
});

test('a commit its pre-commit hook fails offers Fix with AI, which hands it over and names the session', async () => {
  const { bridge, calls } = fakeBridge({
    config: appearanceConfig({}),
    'git status': () =>
      envelope({
        checkout,
        branch: 'main',
        changes: [{ path: 'tide.ts', index: 'A', workingTree: ' ' }],
        hooks: { preCommit: true },
      }),
    'git diff': () => envelope({ checkout, staged: true, path: 'tide.ts', patch: '', rows: [] }),
    'git commit': () => failure('cannot commit: lint: tide.ts:3 missing semicolon', 'usage'),
    'git fix': () => envelope({ passed: false, session: 'aaaaaaaa', how: 'sent' }),
    'git branches': () => envelope({ checkout, branches: [], remotes: [] }),
    'worktrees list': () => envelope([]),
  });
  const byTestId = await renderWithMesa(<GitTab project="lantern-cove" />, bridge);
  await fill(box(), 'Add the tide table');
  await click(commitButton());
  expect(toastTexts(byTestId)).toEqual(['cannot commit: lint: tide.ts:3 missing semicolon']);
  const link = byTestId('toast-link')[0];
  expect(link?.textContent).toContain('Fix with AI');
  await click(link);
  expect(calls).toContainEqual(['--json', 'git', 'fix', '--', 'lantern-cove']);
  expect(toastTexts(byTestId)).toContain("Sent the hook's failure to session aaaaaaaa");
});

test('a rebase stopped on conflicts shows a banner, marks the conflicted rows, and Resolve with AI hands them over', async () => {
  const { bridge, calls } = fakeBridge({
    config: appearanceConfig({}),
    'git status': () =>
      envelope({
        checkout,
        branch: null,
        operation: 'rebase',
        changes: [
          { path: 'tide.ts', index: 'U', workingTree: 'U', conflicted: true },
          { path: 'src/harbour.ts', index: 'A', workingTree: 'A', conflicted: true },
          { path: 'README.md', index: 'M', workingTree: ' ' },
        ],
      }),
    'git diff': () => envelope({ checkout, staged: false, path: 'tide.ts', patch: '', rows: [] }),
    'git resolve': () => envelope({ session: 'aaaaaaaa', how: 'started' }),
    'git branches': () => envelope({ checkout, branches: [], remotes: [] }),
    'worktrees list': () => envelope([]),
  });
  const byTestId = await renderWithMesa(<GitTab project="lantern-cove" />, bridge);
  const banner = document.querySelector('[role="status"]');
  expect(banner?.textContent).toContain('Rebase in progress: 2 conflicted files');
  const rows = [...document.querySelectorAll('button[title$="(conflicted)"]')];
  expect(rows.map((row) => row.getAttribute('title'))).toEqual([
    'src/harbour.ts (conflicted)',
    'tide.ts (conflicted)',
  ]);
  // A conflicted file is listed once, under Changes, never as staged.
  expect(document.querySelector('[aria-label="Unstage tide.ts"]')).toBeNull();
  await click(button('Resolve with AI'));
  expect(calls).toContainEqual(['--json', 'git', 'resolve', '--', 'lantern-cove']);
  expect(toastTexts(byTestId)).toContain('Started session aaaaaaaa to resolve the conflicts');
});

test('no banner shows without an operation in progress', async () => {
  await renderWithMesa(<GitTab project="lantern-cove" />, bridge());
  expect(button('Resolve with AI')).toBeUndefined();
});

test('a failed commit with no pre-commit hook offers no Fix with AI', async () => {
  const { bridge } = staged(() => envelope({}));
  const byTestId = await renderWithMesa(<GitTab project="lantern-cove" />, async (args, stdin) =>
    args[1] === 'git' && args[2] === 'commit'
      ? failure('cannot commit: nothing added', 'usage')
      : bridge(args, stdin),
  );
  await fill(box(), 'x');
  await click(commitButton());
  expect(toastTexts(byTestId)).toEqual(['cannot commit: nothing added']);
  expect(byTestId('toast-link')).toEqual([]);
});

test('Write PR text drafts an editable title and body, copies each, and regenerates', async () => {
  let answer = { title: 'Add the tide table', body: 'It lists high and low water.' };
  const { bridge, calls } = fakeBridge({
    config: appearanceConfig({}),
    'git status': () => envelope({ checkout, branch: 'tides', changes: [] }),
    'git tracking': () =>
      envelope({ checkout, branch: 'tides', remote: 'origin', upstream: 'tides' }),
    'git pr-text': () => envelope({ ...answer, run: { session: 'aaaaaaaa', durationMs: 900 } }),
    'worktrees list': () => envelope([]),
  });
  const platform = fakePlatform();
  const byTestId = await renderWithMesa(<GitTab project="lantern-cove" />, bridge, platform);
  await click(button('Remote'));
  await click(button('Write PR text'));
  expect(calls).toContainEqual(['--json', 'git', 'pr-text', '--', 'lantern-cove']);
  const title = document.getElementById('pr-text-title') as HTMLInputElement;
  const body = document.getElementById('pr-text-body') as HTMLTextAreaElement;
  expect([title.value, body.value]).toEqual(['Add the tide table', 'It lists high and low water.']);
  await fill(title, 'Add the harbour tide table');
  await click(button('Copy title'));
  await click(button('Copy body'));
  expect(platform.pasteboard).toEqual([
    'Add the harbour tide table',
    'It lists high and low water.',
  ]);
  answer = { title: 'Tide table', body: 'Second draft.' };
  await click(byTestId('pr-text-regenerate')[0]);
  expect(calls.filter((args) => args[2] === 'pr-text')).toHaveLength(2);
  expect([title.value, body.value]).toEqual(['Tide table', 'Second draft.']);
});
