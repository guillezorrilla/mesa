// @vitest-environment happy-dom
import type { DiffRow } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import {
  appearanceConfig,
  click,
  diffMeta,
  envelope,
  fakeBridge,
  fill,
  press,
  renderWithMesa,
} from '@/lib/testing';
import { GitTab } from '../GitTab';

const checkout = { project: 'lantern-cove', path: '/h/src/lantern-cove', registered: true };
const context = (line: number): DiffRow => ({
  kind: 'context',
  left: `line ${line}`,
  right: `line ${line}`,
  oldLine: line,
  newLine: line,
});
// Changes at lines 2 and 18 of 20, ten unchanged lines apart: two hunks, as Git splits them.
const tide: DiffRow[] = [
  diffMeta('diff --git a/tide.md b/tide.md'),
  diffMeta('index 111..222 100644'),
  context(1),
  { kind: 'change', left: 'line 2', right: 'high water', oldLine: 2, newLine: 2 },
  ...[3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17].map(context),
  { kind: 'change', left: 'line 18', right: 'low water', oldLine: 18, newLine: 18 },
  context(19),
  context(20),
];
const kelp: DiffRow[] = [
  diffMeta('diff --git a/kelp.md b/kelp.md'),
  diffMeta('new file mode 100644'),
  { kind: 'change', left: '', right: 'kelp', newLine: 1 },
];
const work = () =>
  fakeBridge({
    config: appearanceConfig({}),
    profile: () => envelope({ profile: 'default' }),
    'git status': () =>
      envelope({
        checkout,
        branch: 'main',
        changes: [
          { path: 'tide.md', index: 'M', workingTree: 'M' },
          { path: 'kelp.md', index: '?', workingTree: '?' },
        ],
      }),
    'git diff': (args) =>
      envelope({
        checkout,
        staged: args.includes('--staged'),
        patch: '',
        rows: args.includes('--staged') ? tide : [...tide, ...kelp],
      }),
    'git stage': () => envelope({ checkout, path: 'tide.md', action: 'stage', hunk: 1 }),
    'git unstage': () => envelope({ checkout, path: 'tide.md', action: 'unstage', hunk: 1 }),
    'git branches': () => envelope({ checkout, branches: [], remotes: [] }),
    'worktrees list': () => envelope([]),
  });
const section = (file: string) =>
  document.querySelector<HTMLElement>(`[data-diff-file="${file}"]`) ?? undefined;
const inside = (file: string, label: string) =>
  section(file)?.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;

beforeEach(() => localStorage.clear());

test.each([
  ['changes:tide.md', 'Stage hunk 2', 'stage'],
  ['staged:tide.md', 'Unstage hunk 2', 'unstage'],
])('%s: %s sends that hunk with the range it showed', async (file, label, verb) => {
  const { bridge, calls } = work();
  await renderWithMesa(<GitTab project="lantern-cove" />, bridge);
  expect(section(file)?.textContent).toContain('@@ -1,5 +1,5 @@');
  expect(section(file)?.textContent).toContain('@@ -15,6 +15,6 @@');
  await click(inside(file, label));
  expect(calls).toContainEqual([
    '--json',
    'git',
    verb,
    '--hunk',
    '1',
    '--expect=-15,6 +15,6',
    '--',
    'lantern-cove',
    'tide.md',
  ]);
});

test('F7 goes through the changes of every file, past those marked Viewed, which stay folded', async () => {
  const { bridge } = work();
  await renderWithMesa(<GitTab project="lantern-cove" />, bridge);
  const diff = () => document.querySelector<HTMLElement>('[aria-label="Git diff"]');
  const bar = () => document.querySelector('[aria-label="Git status"]')?.textContent;
  // Two staged, two not, and the new file.
  expect(bar()).toContain('5 changes');
  await press(diff(), 'F7');
  await press(diff(), 'F7');
  expect(bar()).toContain('2 of 5');
  await press(diff(), 'F7', { shiftKey: true });
  expect(bar()).toContain('1 of 5');

  await click(inside('staged:tide.md', 'Viewed tide.md'));
  expect(section('staged:tide.md')?.textContent).not.toContain('high water');
  expect(section('changes:tide.md')?.textContent).toContain('high water');
  expect(bar()).toContain('3 changes');
  await renderWithMesa(<GitTab project="lantern-cove" />, work().bridge);
  expect(section('staged:tide.md')?.textContent).not.toContain('high water');
});

test('another base is read alone, as it holds staged changes and new files already', async () => {
  const { bridge, calls } = work();
  await renderWithMesa(<GitTab project="lantern-cove" />, bridge);
  const text = (words: string, among: string) =>
    [...document.querySelectorAll<HTMLElement>(among)].find((each) =>
      each.textContent?.includes(words),
    );
  await click(text('the last commit', 'button'));
  await fill(document.querySelector<HTMLInputElement>('[cmdk-input]'), 'feat/kelp');
  await click(text('feat/kelp', '[cmdk-item]'));
  expect(calls).toContainEqual([
    '--json',
    'git',
    'diff',
    '--base',
    'feat/kelp',
    '--',
    'lantern-cove',
  ]);
});

test('hiding whitespace changes reads the diff without them, kept, and leaves no hunks to pick', async () => {
  const { bridge, calls } = work();
  await renderWithMesa(<GitTab project="lantern-cove" />, bridge);
  await click(
    document.querySelector<HTMLElement>('[aria-label="How the diff looks"]') ?? undefined,
  );
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="menuitemcheckbox"]')].find(
      (item) => item.textContent === 'Hide whitespace changes',
    ),
  );
  expect(calls).toContainEqual(expect.arrayContaining(['--staged', '--ignore-whitespace']));
  expect(inside('changes:tide.md', 'Stage hunk 2')).toBeUndefined();
  expect(localStorage.getItem('mesa.diff.default.look')).toContain('"ignoreSpace":true');
});
