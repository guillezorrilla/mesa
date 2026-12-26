// @vitest-environment happy-dom
import type { StaleWorktree } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { useCommand } from '@/lib/calls/useCommand';
import {
  click,
  deferred,
  envelope,
  failure,
  fakeBridge,
  renderWithMesa,
  toasts,
} from '@/lib/testing';
import { WorktreesSection } from '../WorktreesSection';

const DAY = 86_400_000;
const stale = (branch: string, sizeBytes: number | null, extra: Partial<StaleWorktree> = {}) => ({
  path: `/h/w/${branch}`,
  branch,
  reason: 'pr-merged' as const,
  sizeBytes,
  lastActivity: new Date(Date.now() - 34 * DAY).toISOString(),
  ...extra,
});
const ROWS = [
  stale('feature/tide-chart', 1_300_000_000),
  stale('feature/harbour', 900_000_000, { reason: 'merged' }),
  stale('fix/buoy', 600_000_000),
];
const scanned = (rows: StaleWorktree[], unknown = 0) =>
  envelope({
    project: 'lantern-cove',
    base: 'main',
    idleDays: 7,
    rows,
    totalBytes: rows.reduce((sum, row) => sum + (row.sizeBytes ?? 0), 0),
    unknown,
  });
const tree = (branch: string, extra = {}) => ({
  path: `/h/w/${branch}`,
  main: false,
  state: 'ready',
  branch,
  holders: [],
  ...extra,
});
const LIST = [
  { ...tree('main'), path: '/h/src/lantern-cove', main: true },
  ...ROWS.map((row) => tree(row.branch)),
];
const only = (args: string[]) =>
  args.filter((arg) => arg.startsWith('--only=')).map((arg) => arg.slice('--only='.length));
/** Preview then apply, each removing every row asked for. */
const REMOVES = {
  'worktrees preview': (args: string[]) =>
    envelope({
      token: 'batch-token',
      rows: ROWS.filter((row) => only(args).includes(row.path)),
      leftOut: [],
    }),
};

function Section(props: { onChanges?: (path: string) => void }) {
  const worktrees = useCommand('worktrees.list', { project: 'lantern-cove' });
  return worktrees.data ? (
    <WorktreesSection
      project="lantern-cove"
      exists
      worktrees={worktrees}
      onSession={() => {}}
      onNewSession={() => {}}
      onNewWorktree={() => {}}
      onChanges={props.onChanges ?? (() => {})}
    />
  ) : null;
}

const dialog = () => document.querySelector<HTMLElement>('[data-testid="review-worktrees"]');
const button = (name: string) =>
  [...document.querySelectorAll<HTMLElement>('button')].find(
    (each) => (each.getAttribute('aria-label') ?? each.textContent?.trim()) === name,
  );
const removeButton = () =>
  document.querySelector<HTMLButtonElement>('[data-testid="review-remove"]') ?? undefined;
const phases = () =>
  [...document.querySelectorAll<HTMLElement>('[data-testid="review-row"]')].map((row) => [
    row.querySelector('.font-mono')?.textContent,
    row.dataset.phase,
  ]);
const wait = (ms: number) => act(async () => new Promise((done) => setTimeout(done, ms)));

beforeEach(() => localStorage.clear());

test('Review worktrees lists the finished worktrees, all checked, and removes those still checked', async () => {
  const { bridge, calls } = fakeBridge({
    'worktrees list': () => envelope(LIST),
    'worktrees stale': () => scanned(ROWS, 1),
    ...REMOVES,
    'worktrees apply': () =>
      envelope({
        rows: [ROWS[0], ROWS[2]],
        freedBytes: 1_900_000_000,
        left: [],
        receipt: null,
      }),
  });
  const byTestId = await renderWithMesa(<Section />, bridge);
  await click(button('Review worktrees'));
  expect(dialog()?.textContent).toContain('Finished in lantern-cove');
  expect(dialog()?.textContent).toContain('Pull request merged, last active 34 days ago');
  expect(dialog()?.textContent).toContain('Merged into main, last active 34 days ago');
  expect(dialog()?.textContent).toContain('1 worktree left out');
  expect(dialog()?.textContent).not.toContain('lost registration');
  expect(removeButton()?.textContent).toBe('Remove 3 worktrees, frees 2.8 GB');

  await click(button('Remove feature/harbour'));
  expect(removeButton()?.textContent).toBe('Remove 2 worktrees, frees 1.9 GB');
  await click(removeButton());
  expect(calls).toContainEqual([
    '--json',
    'worktrees',
    'preview',
    '--action=remove',
    '--stale',
    '--only=/h/w/feature/tide-chart',
    '--only=/h/w/fix/buoy',
    '--',
    'lantern-cove',
  ]);
  expect(calls).toContainEqual([
    '--json',
    'worktrees',
    'apply',
    '--action=remove',
    '--stale',
    '--token=batch-token',
    '--',
    'lantern-cove',
  ]);
  expect(dialog()).toBeNull();
  expect(toasts(byTestId)).toEqual([['confirmation', 'Removed 2 worktrees, freed 1.9 GB']]);
});

test('closing and opening it again keeps the scan and the boxes', async () => {
  const { bridge, calls } = fakeBridge({
    'worktrees list': () => envelope(LIST),
    'worktrees stale': () => scanned(ROWS),
  });
  await renderWithMesa(<Section />, bridge);
  await click(button('Review worktrees'));
  await click(button('Remove fix/buoy'));
  await click(button('Cancel'));
  expect(dialog()).toBeNull();
  await click(button('Review worktrees'));
  expect(removeButton()?.textContent).toBe('Remove 2 worktrees, frees 2.2 GB');
  expect(calls.filter((args) => args[2] === 'stale')).toHaveLength(1);
  await click(button('Scan again'));
  expect(calls.filter((args) => args[2] === 'stale')).toHaveLength(2);
});

test('rows arrive while it scans, and nothing can be removed until it ends', async () => {
  const scan = deferred();
  const { bridge } = fakeBridge({
    'worktrees list': () => envelope(LIST),
    'worktrees stale': () => scan.promise,
    'worktrees progress': () =>
      envelope({ scan: { done: 7, total: 12, rows: ROWS.slice(0, 1) }, remove: null }),
  });
  await renderWithMesa(<Section />, bridge);
  await click(button('Review worktrees'));
  await wait(1_100);
  expect(dialog()?.textContent).toContain('Scanning 7 of 12');
  expect(dialog()?.textContent).toContain('You can close this; the scan keeps going.');
  expect(phases()).toEqual([['feature/tide-chart', 'pick']]);
  expect(removeButton()?.disabled).toBe(true);
  await act(async () => scan.resolve(scanned(ROWS)));
  expect(phases()).toHaveLength(3);
  expect(removeButton()?.disabled).toBe(false);
});

test('a removal shows each row as it goes, and the one that stopped it names why', async () => {
  const applied = deferred();
  let opened = '';
  const { bridge, calls } = fakeBridge({
    'worktrees list': () => envelope(LIST),
    'worktrees stale': () => scanned(ROWS),
    ...REMOVES,
    'worktrees progress': () =>
      envelope({
        scan: null,
        remove: { done: 1, total: 3, rows: [ROWS[0]], current: ROWS[1]?.path },
      }),
    'worktrees apply': () => applied.promise,
  });
  const byTestId = await renderWithMesa(
    <Section
      onChanges={(path) => {
        opened = path;
      }}
    />,
    bridge,
  );
  await click(button('Review worktrees'));
  await click(removeButton());
  await wait(1_100);
  expect(phases()).toEqual([
    ['feature/tide-chart', 'gone'],
    ['feature/harbour', 'going'],
    ['fix/buoy', 'waiting'],
  ]);
  expect(dialog()?.textContent).toContain('Removing 2 of 3, 1.3 GB freed so far');

  await act(async () =>
    applied.resolve(
      envelope({
        rows: [ROWS[0]],
        freedBytes: 1_300_000_000,
        left: [ROWS[2]?.path],
        failed: { path: ROWS[1]?.path, message: '1 file changed since the scan' },
        receipt: null,
      }),
    ),
  );
  expect(phases()).toEqual([
    ['feature/harbour', 'failed'],
    ['fix/buoy', 'pick'],
  ]);
  expect(dialog()?.textContent).toContain('Removed 1 worktree, freed 1.3 GB. Stopped at one');
  expect(dialog()?.textContent).toContain('Not removed: 1 file changed since the scan');
  expect(removeButton()?.textContent).toBe('Remove the other one, frees 600.0 MB');
  expect(toasts(byTestId)).toEqual([['confirmation', 'Removed 1 worktree, freed 1.3 GB']]);
  await click(removeButton());
  expect(only(calls.filter((args) => args[2] === 'preview').at(-1) ?? [])).toEqual([ROWS[2]?.path]);
  // The one that stopped the first run was not in the second, and still says why.
  expect(phases()[0]).toEqual(['feature/harbour', 'failed']);
  await click(button('Open worktree'));
  expect(opened).toBe('/h/w/feature/harbour');
});

test('one that is no longer finished stops it before anything goes', async () => {
  const { bridge, calls } = fakeBridge({
    'worktrees list': () => envelope(LIST),
    'worktrees stale': () => scanned(ROWS),
    'worktrees preview': () =>
      envelope({
        token: 'batch-token',
        rows: ROWS.slice(1),
        leftOut: [{ path: ROWS[0]?.path, reason: 'a session is in it' }],
      }),
  });
  await renderWithMesa(<Section />, bridge);
  await click(button('Review worktrees'));
  await click(removeButton());
  expect(calls.some((args) => args[2] === 'apply')).toBe(false);
  expect(dialog()?.textContent).toContain('Nothing was removed.');
  expect(dialog()?.textContent).toContain('Not removed: a session is in it');
  expect(phases().map(([, phase]) => phase)).toEqual(['failed', 'pick', 'pick']);
});

test('Pin and keep pins the worktree and drops its row', async () => {
  const { bridge, calls } = fakeBridge({
    'worktrees list': () => envelope(LIST),
    'worktrees stale': () => scanned(ROWS),
    'worktrees pin': () => envelope({ path: ROWS[0]?.path, pinned: true }),
  });
  await renderWithMesa(<Section />, bridge);
  await click(button('Review worktrees'));
  await click(button('Pin and keep feature/tide-chart'));
  expect(calls).toContainEqual([
    '--json',
    'worktrees',
    'pin',
    '--',
    'lantern-cove',
    '/h/w/feature/tide-chart',
  ]);
  expect(phases().map(([name]) => name)).toEqual(['feature/harbour', 'fix/buoy']);
  expect(removeButton()?.textContent).toBe('Remove 2 worktrees, frees 1.5 GB');
});

test('a lost registration is its own line, forgotten with or without a worktree', async () => {
  const { bridge, calls } = fakeBridge({
    'worktrees list': () => envelope([...LIST, tree('fix/login-redirect', { state: 'stale' })]),
    'worktrees stale': () => scanned([]),
    'worktrees preview': () =>
      envelope({ token: 'prune-token', allowed: true, reasons: [], paths: [], holders: [] }),
    'worktrees apply': () => envelope({ action: 'cleanup', paths: [], receipt: null }),
  });
  const byTestId = await renderWithMesa(<Section />, bridge);
  await click(button('Review worktrees'));
  expect(dialog()?.textContent).toContain('fix/login-redirect: its folder is already gone');
  expect(removeButton()?.textContent).toBe('Forget 1 lost registration');
  await click(removeButton());
  expect(calls).toContainEqual([
    '--json',
    'worktrees',
    'apply',
    '--action=cleanup',
    '--token=prune-token',
    '--',
    'lantern-cove',
  ]);
  expect(toasts(byTestId)).toEqual([['confirmation', 'Forgot 1 lost registration']]);
});

test('with nothing finished it says so, and a scan that fails says why', async () => {
  let reply: unknown = scanned([]);
  const { bridge } = fakeBridge({
    'worktrees list': () => envelope(LIST),
    'worktrees stale': () => reply,
  });
  const byTestId = await renderWithMesa(<Section />, bridge);
  await click(button('Review worktrees'));
  expect(dialog()?.textContent).toContain('Nothing to clean up');
  expect(removeButton()).toBeUndefined();
  reply = failure('git failed', 'internal');
  await click(button('Scan again'));
  expect(toasts(byTestId)).toEqual([['alert', 'git failed']]);
});

test('a pinned card offers Unpin', async () => {
  const { bridge, calls } = fakeBridge({
    'worktrees list': () => envelope([LIST[0], tree('harbour', { pinned: true })]),
    'worktrees unpin': () => envelope({ path: '/h/w/harbour', pinned: false }),
  });
  await renderWithMesa(<Section />, bridge);
  await click(button('Unpin harbour'));
  expect(calls).toContainEqual([
    '--json',
    'worktrees',
    'unpin',
    '--',
    'lantern-cove',
    '/h/w/harbour',
  ]);
});
