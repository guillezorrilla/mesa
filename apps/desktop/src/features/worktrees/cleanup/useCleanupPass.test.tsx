// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { useCommand } from '@/lib/calls/useCommand';
import { envelope, fakeBridge, renderWithMesa } from '@/lib/testing';
import { WorktreesSection } from '../WorktreesSection';
import { useCleanupPass } from './useCleanupPass';

const tree = (branch: string) => ({
  path: `/h/w/${branch}`,
  main: false,
  state: 'ready',
  branch,
  holders: [],
});

function Page() {
  useCleanupPass(true);
  const worktrees = useCommand('worktrees.list', { project: 'lantern-cove' });
  return worktrees.data ? (
    <WorktreesSection
      project="lantern-cove"
      exists
      worktrees={worktrees}
      onSession={() => {}}
      onNewSession={() => {}}
      onNewWorktree={() => {}}
      onChanges={() => {}}
    />
  ) : null;
}

test('a worktree the sweep removed leaves the cards on screen', async () => {
  let swept = false;
  let finish = () => {};
  const { bridge } = fakeBridge({
    'worktrees list': () =>
      envelope(swept ? [tree('fix/buoy')] : [tree('fix/buoy'), tree('feature/tide-chart')]),
    'worktrees sweep': () =>
      new Promise((resolve) => {
        finish = () => {
          swept = true;
          const rows = [{ path: '/h/w/feature/tide-chart', branch: 'feature/tide-chart' }];
          resolve(envelope({ swept: true, projects: [{ project: 'lantern-cove', rows }] }));
        };
      }),
  });
  await renderWithMesa(<Page />, bridge);
  expect(document.body.textContent).toContain('feature/tide-chart');
  finish();
  await expect.poll(() => document.body.textContent).not.toContain('feature/tide-chart');
  expect(document.body.textContent).toContain('fix/buoy');
});
