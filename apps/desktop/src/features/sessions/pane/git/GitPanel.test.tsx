// @vitest-environment happy-dom
import type { GitChange } from '@mesa/core';
import { beforeEach, expect, test, vi } from 'vitest';
import {
  appearanceConfig,
  button,
  click,
  diffMeta,
  envelope,
  failure,
  fakeBridge,
  fill,
  press,
  renderWithMesa,
  toastTexts,
} from '@/lib/testing';
import { NavigateContext } from '@/lib/window/useNavigate';
import { type SessionFiles, SessionFilesContext } from '../files/sessionFiles';
import { GitPanel } from './GitPanel';

const checkout = { project: 'lantern-cove', path: '/h/reef', registered: false };
const patch = (path: string) => [
  diffMeta(`diff --git a/${path} b/${path}`),
  { kind: 'change', left: 'old', right: 'new', oldLine: 3, newLine: 3 },
];
const CHANGES: GitChange[] = [
  { path: 'src/tide.ts', index: 'M', workingTree: ' ' },
  { path: 'src/gull.ts', index: ' ', workingTree: 'M' },
];

const open = vi.fn();
const onChecks = vi.fn();
const show = async (over: {
  changes?: GitChange[];
  pr?: number;
  upstream?: string;
  answers?: Parameters<typeof fakeBridge>[0];
}) => {
  const fake = fakeBridge({
    config: appearanceConfig({}),
    'git status': () =>
      envelope({
        checkout,
        branch: 'feat/tide',
        changes: over.changes ?? CHANGES,
        operation: null,
        hooks: { preCommit: false },
      }),
    'git diff': (args) =>
      envelope({
        checkout,
        rows: args.includes('--staged')
          ? patch('src/tide.ts')
          : args.includes('--base')
            ? patch('src/chart.ts')
            : patch('src/gull.ts'),
      }),
    'git branches': () =>
      envelope({
        checkout,
        branches: [
          { name: 'feat/tide', oid: 'a', current: true, upstream: over.upstream },
          { name: 'main', oid: 'b', current: false },
        ],
        remotes: ['origin/main', 'origin/release/0.4', 'origin/feat/tide'],
        default: 'origin/main',
        ahead: 2,
      }),
    'git commit': () => envelope({ checkout, oid: 'c'.repeat(40), summary: 'x' }),
    'git push': () => envelope({ checkout, remote: 'origin', upstream: 'feat/tide' }),
    'git stage': () => envelope({ checkout, path: 'src/gull.ts', action: 'stage' }),
    ...over.answers,
  });
  const byTestId = await renderWithMesa(
    <NavigateContext value={vi.fn()}>
      <SessionFilesContext value={{ open } as unknown as SessionFiles}>
        <GitPanel
          session="aaaaaaaa"
          project="lantern-cove"
          checkout="/h/reef"
          pr={over.pr}
          onChecks={onChecks}
        />
      </SessionFilesContext>
    </NavigateContext>,
    fake.bridge,
  );
  const ran = (...words: string[]) =>
    fake.calls.filter((args) => words.every((word, index) => args[index + 1] === word));
  return { ran, byTestId };
};
const text = () => document.body.textContent ?? '';
const field = (label: string) =>
  document.querySelector<HTMLInputElement>(`[aria-label="${label}"]`);
const named = (words: string) =>
  [...document.querySelectorAll('button')].find((each) => each.textContent?.trim() === words);
const item = (words: string) =>
  [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((each) =>
    each.textContent?.includes(words),
  );
const inForm = (label: string) => {
  const id = [...document.querySelectorAll('label')].find((each) => each.textContent === label);
  return document.getElementById(id?.getAttribute('for') ?? '') as HTMLInputElement | null;
};

beforeEach(() => {
  localStorage.clear();
  open.mockClear();
  onChecks.mockClear();
});

test('the branch, what is staged and what is not; a file opens beside the session on its changes', async () => {
  const { ran } = await show({});
  expect(text()).toContain('feat/tide');
  expect(text()).toContain('2 ahead of main, 2 files changed');
  expect(named('Staged1')).toBeDefined();
  expect(named('Changes1')).toBeDefined();
  await click(document.querySelector<HTMLElement>('[title="src/gull.ts"]') ?? undefined);
  expect(open).toHaveBeenCalledWith('aaaaaaaa', { path: 'src/gull.ts', line: 3, view: 'changes' });
  await click(field('Stage src/gull.ts') ?? undefined);
  expect(ran('git', 'stage')).toHaveLength(1);
});

test('a commit takes what is staged; Commit and push waits until the branch is on origin', async () => {
  const { ran } = await show({});
  expect(named('Commit 1 file')?.disabled).toBe(true);
  await fill(field('Commit message'), 'Show the tide');
  await press(field('More ways to commit'), 'Enter');
  expect(item('Commit and push')?.hasAttribute('data-disabled')).toBe(true);
  await press(item('Stage all'), 'Escape');
  await click(named('Commit 1 file'));
  expect(ran('git', 'commit')[0]).toContain('--message=Show the tide');
  expect(field('Commit message')?.value).toBe('');
  expect(ran('git', 'push')).toHaveLength(0);
});

test('Commit and push commits, then pushes', async () => {
  const { ran } = await show({ upstream: 'origin/feat/tide' });
  await fill(field('Commit message'), 'Show the tide');
  await press(field('More ways to commit'), 'Enter');
  await click(item('Commit and push'));
  expect(ran('git', 'commit')).toHaveLength(1);
  expect(ran('git', 'push')).toHaveLength(1);
});

test('Create PR opens its form in place; Write both fills it, and its checks show once made', async () => {
  const made = { project: 'lantern-cove', provider: 'bitbucket', number: 47, url: 'x' };
  const { ran } = await show({
    answers: {
      'git pr-text': () => envelope({ title: 'Tide alarms', body: 'Rings at high tide.' }),
      'prs create': () => envelope(made),
    },
  });
  await click(named('Create PR'));
  expect(text()).toContain('2 changed files not committed: they stay out.');
  expect(ran('git', 'pr-text')).toHaveLength(0);
  await click(named('Write both for me'));
  expect(ran('git', 'pr-text')[0]).toContain('origin/main');
  expect(inForm('Title')?.value).toBe('Tide alarms');
  // Words are there now, so writing again asks first.
  await click(named('Write both for me'));
  expect(text()).toContain('Replace your title and description?');
  await click(named('Cancel'));
  expect(ran('git', 'pr-text')).toHaveLength(1);
  await click(document.querySelector<HTMLElement>('[role="checkbox"]') ?? undefined);
  await click(named('Create draft'));
  expect(ran('prs', 'create')).toEqual([
    [
      '--json',
      'prs',
      'create',
      '--checkout',
      '/h/reef',
      '--title=Tide alarms',
      '--body=Rings at high tide.',
      '--base=main',
      '--draft',
      '--',
      'lantern-cove',
    ],
  ]);
  expect(onChecks).toHaveBeenCalled();
  expect(inForm('Title')).toBeNull();
});

test('a pull request that could not be made says why and keeps the words', async () => {
  const { byTestId } = await show({
    answers: { 'prs create': () => failure('cannot push feat/tide to origin: denied', 'usage') },
  });
  await click(named('Create PR'));
  await fill(inForm('Title'), 'Tide alarms');
  await click(
    document.querySelector<HTMLElement>(
      'form[aria-label="New pull request"] button[type="submit"]',
    ) ?? undefined,
  );
  expect(toastTexts(byTestId)).toEqual(['cannot push feat/tide to origin: denied']);
  expect(inForm('Title')?.value).toBe('Tide alarms');
});

test('a project only on this Mac offers GitHub in place of Create PR', async () => {
  await show({ answers: { 'prs setup': () => envelope([{ project: 'lantern-cove' }]) } });
  expect(named('Create PR')).toBeUndefined();
  expect(text()).toContain('Put it on GitHub');
});

test('with its pull request open its number goes to Checks, and a clean checkout lists its commits', async () => {
  await show({ pr: 47, changes: [] });
  expect(named('Create PR')).toBeUndefined();
  await click(button('#47'));
  expect(onChecks).toHaveBeenCalled();
  expect(text()).toContain('Nothing to commit. 2 commits ahead of main.');
  expect(text()).toContain('chart.ts');
});
