// @vitest-environment happy-dom
import type { Config } from '@mesa/core';
import { act } from 'react';
import { afterEach, expect, test, vi } from 'vitest';
import { App } from '@/app/App';
import { SettingsDialog } from '@/features/settings/SettingsDialog';
import { click, envelope, fakeBridge, managedRow, PROJECTS, renderWithMesa } from '@/lib/testing';
import { CLEANUP_PASS_MS } from './useCleanupPass';

const row = (branch: string, sizeBytes: number) => ({
  path: `/h/w/${branch}`,
  branch,
  reason: 'merged',
  sizeBytes,
  lastActivity: new Date(Date.now() - 12 * 86_400_000).toISOString(),
});
const PREVIEW = {
  projects: [
    {
      project: 'lantern-cove',
      afterDays: 7,
      rows: [row('feat/tide', 2_000_000_000), row('feat/buoy', 1_000_000_000)],
      totalBytes: 3_000_000_000,
      unknown: 0,
    },
    { project: 'tide-pool', afterDays: 7, rows: [], totalBytes: 0, unknown: 1 },
  ],
  errors: [],
};
const configOf = async (cleanupAfterDays: number) => {
  const healthy = (await fakeBridge().bridge(['--json', 'config'])) as { data: Config };
  const { worktrees } = healthy.data;
  return () => envelope({ ...healthy.data, worktrees: { ...worktrees, cleanupAfterDays } });
};
const settings = (bridge: Parameters<typeof renderWithMesa>[1]) =>
  renderWithMesa(
    <SettingsDialog
      open
      onOpenChange={() => {}}
      category="git"
      doctorBusy={false}
      onRecheck={() => {}}
      onNavigate={() => {}}
      onReplayTour={() => {}}
      onChanged={() => {}}
    />,
    bridge,
  );
const dialog = () => document.querySelector<HTMLElement>('[data-testid="cleanup-on"]');
const option = (text: string) =>
  [...document.querySelectorAll<HTMLElement>('[role="radio"]')].find(
    (each) => each.textContent === text,
  );
const sets = (calls: string[][]) =>
  calls.filter((args) => args[2] === 'set').map((args) => args.slice(-2));
const sweeps = (calls: string[][]) =>
  calls.filter((args) => args[2] === 'sweep' && !args.includes('--preview'));

afterEach(() => vi.useRealTimers());

test('turning cleanup on shows what goes now, pins one out of it, and asks first', async () => {
  const { bridge, calls } = fakeBridge({
    config: await configOf(0),
    'config set': () => envelope({}),
    'worktrees sweep': () => envelope(PREVIEW),
    'worktrees pin': () => envelope({ path: '/h/w/feat/buoy', pinned: true }),
  });
  await settings(bridge);
  expect(option('Off')?.getAttribute('aria-checked')).toBe('true');
  await click(option('7 days'));
  expect(calls).toContainEqual(['--json', 'worktrees', 'sweep', '--preview', '--after=7']);
  expect(dialog()?.textContent).toContain('Remove finished worktrees after 7 days?');
  expect(dialog()?.textContent).toContain('Mesa removes these 2 within the hour');
  expect(dialog()?.textContent).toContain('Frees 3.0 GB now');
  expect(dialog()?.textContent).toContain('1 worktree could not be read and stays');
  expect(dialog()?.querySelector('[aria-label="tide-pool"]')).toBeNull();

  await click(
    dialog()?.querySelector<HTMLElement>('[aria-label="Pin and keep feat/buoy"]') ?? undefined,
  );
  expect(calls).toContainEqual([
    '--json',
    'worktrees',
    'pin',
    '--',
    'lantern-cove',
    '/h/w/feat/buoy',
  ]);
  expect(dialog()?.textContent).toContain('1 of 2, 2.0 GB');
  expect(dialog()?.textContent).toContain('Frees 2.0 GB now');
  expect(sets(calls)).toEqual([]);
  await click(
    document.querySelector<HTMLElement>('[data-testid="cleanup-on-confirm"]') ?? undefined,
  );
  expect(sets(calls)).toEqual([['worktrees.cleanupAfterDays', '7']]);
  expect(dialog()).toBeNull();
});

test('a shorter time asks too; a longer one and Off are saved at once', async () => {
  const { bridge, calls } = fakeBridge({
    config: await configOf(14),
    'config set': () => envelope({}),
    'worktrees sweep': () => envelope({ projects: [], errors: [] }),
  });
  await settings(bridge);
  await click(option('7 days'));
  expect(dialog()?.textContent).toContain('Nothing would go now');
  await click(
    [...(dialog()?.querySelectorAll('button') ?? [])].find((b) => b.textContent === 'Cancel'),
  );
  expect(sets(calls)).toEqual([]);
  await click(option('30 days'));
  await click(option('Off'));
  expect(sets(calls)).toEqual([
    ['worktrees.cleanupAfterDays', '30'],
    ['worktrees.cleanupAfterDays', '0'],
  ]);
});

test('the app asks for a sweep while a profile or project setting is on, and not while off', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const on = fakeBridge({
    config: await configOf(7),
    'worktrees sweep': () => envelope({ swept: true, projects: [] }),
  });
  await renderWithMesa(<App />, on.bridge);
  expect(sweeps(on.calls)).toEqual([['--json', 'worktrees', 'sweep']]);
  await act(async () => vi.advanceTimersByTime(CLEANUP_PASS_MS));
  expect(sweeps(on.calls)).toHaveLength(2);

  const off = fakeBridge({ projects: () => envelope(PROJECTS) });
  await renderWithMesa(<App />, off.bridge);
  expect(sweeps(off.calls)).toEqual([]);

  const own = fakeBridge({
    projects: () =>
      envelope(
        PROJECTS.map((each) => ({ ...each, overrides: { worktrees: { cleanupAfterDays: 14 } } })),
      ),
    'worktrees sweep': () => envelope({ swept: true, projects: [] }),
  });
  await renderWithMesa(<App />, own.bridge);
  expect(sweeps(own.calls)).toHaveLength(1);
});

test('showing a session records that its worktree was opened', async () => {
  const worktree = { path: '/h/w/tide', branch: 'tide' };
  const { bridge, calls } = fakeBridge({
    projects: () => envelope(PROJECTS),
    sessions: () => envelope([managedRow('aaaaaaaa', { worktree })]),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  const visits = () => calls.filter((args) => args[2] === 'visit' && args[1] === 'worktrees');
  await click(byTestId('sidebar-session')[0]);
  expect(visits()).toEqual([
    ['--json', 'worktrees', 'visit', '--', managedRow('aaaaaaaa').project, '/h/w/tide'],
  ]);
});
