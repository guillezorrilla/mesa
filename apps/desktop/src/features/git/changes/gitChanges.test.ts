import { expect, test } from 'vitest';
import { gitSections } from './gitChanges';
import { listOrder } from './listOrder';

const changes = [
  { path: 'src/b.ts', index: 'M', workingTree: 'M' },
  { path: 'README.md', index: ' ', workingTree: 'M' },
  { path: '.codex/agents/a.toml', index: '?', workingTree: '?' },
  { path: 'src/a.ts', index: 'A', workingTree: ' ' },
];

test('a change staged and edited again is listed in both sections; untracked only in Changes', () => {
  const [staged, unstaged] = gitSections(changes, '');
  expect(staged?.entries.map((entry) => [entry.change.path, entry.code])).toEqual([
    ['src/b.ts', 'M'],
    ['src/a.ts', 'A'],
  ]);
  expect(unstaged?.entries.map((entry) => [entry.change.path, entry.code])).toEqual([
    ['src/b.ts', 'M'],
    ['README.md', 'M'],
    ['.codex/agents/a.toml', '?'],
  ]);
});

test('the filter drops empty sections, and the diff follows the list, in folders or flat', () => {
  const filtered = gitSections(changes, 'README');
  expect(filtered.map((section) => section.title)).toEqual(['Changes']);
  const order = (tree: boolean) => listOrder(gitSections(changes, ''), tree).map(({ key }) => key);
  expect(order(true)).toEqual([
    'staged:src/a.ts',
    'staged:src/b.ts',
    'changes:.codex/agents/a.toml',
    'changes:src/b.ts',
    'changes:README.md',
  ]);
  expect(order(false)).toEqual([
    'staged:src/a.ts',
    'staged:src/b.ts',
    'changes:.codex/agents/a.toml',
    'changes:README.md',
    'changes:src/b.ts',
  ]);
});
