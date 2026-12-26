// @vitest-environment happy-dom
import type { PrDetail, TreeRow } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { PrScreen } from '@/features/prs/pullRequest/PrScreen';
import {
  click,
  envelope,
  failure,
  fakeBridge,
  hoursAgo,
  managedRow,
  prDetail,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { NavigateContext } from '@/lib/window/useNavigate';
import type { WorkspaceView } from '@/lib/window/workspaceView';

beforeEach(() => localStorage.clear());

/** The PR screen with the board's sessions and the project's agent; the views it opened. */
async function startable(
  pr: PrDetail,
  opts: {
    sessions?: TreeRow[];
    agent?: string | null;
    start?: () => unknown;
    usual?: 'drafts' | 'post';
  } = {},
) {
  const views: WorkspaceView[] = [];
  let review = opts.usual ?? 'drafts';
  const { bridge, calls } = fakeBridge({
    'prs show': () => envelope(pr),
    'prs defaults': (args) => {
      if (args.includes('--review')) review = args.includes('post') ? 'post' : 'drafts';
      return envelope({ review, bar: 7 });
    },
    'prs start':
      opts.start ??
      (() =>
        envelope({
          session: 'rev00001',
          round: 1,
          mode: 'drafts',
          worktree: '/wt/review/477',
          head: 'abc1234',
          existing: false,
        })),
  });
  const byTestId = await renderWithMesa(
    <NavigateContext value={(view) => views.push(view)}>
      <PrScreen
        project={pr.project}
        number={pr.number}
        sessions={opts.sessions ?? []}
        agent={'agent' in opts ? opts.agent : 'claude'}
        onBack={() => undefined}
      />
    </NavigateContext>,
    bridge,
  );
  const asked = (command: string) =>
    calls.filter((c) => c[1] === 'prs' && c[2] === command).map((c) => c.slice(1).join(' '));
  const started = () => asked('start');
  const saved = () => asked('defaults').filter((c) => c.includes('--review'));
  const shows = () =>
    calls.filter((c) => c[1] === 'prs' && c[2] === 'show' && c[3] !== '--kept').length;
  return { byTestId, views, started, saved, shows };
}

test('Start review leaves drafts until the project posts, then opens the new session on its own, once', async () => {
  const { byTestId, views, started, shows } = await startable(prDetail({ bucket: 'need' }));
  expect(byTestId('start-review')[0]?.textContent).toBe('Start review');
  await click(byTestId('start-review')[0]);
  expect(started()).toEqual(['prs start --drafts -- storefront 477']);
  // The start reads the PR itself: the screen's own read is the only prs show.
  expect(shows()).toBe(1);
  expect(views).toEqual([{ kind: 'session', id: 'rev00001' }]);
});

test('the menu starts this one review the other way, and keeps nothing', async () => {
  const { byTestId, started, saved, views } = await startable(prDetail());
  await click(byTestId('review-mode')[0]);
  await click(byTestId('review-mode-post')[0]);
  expect(started()).toEqual(['prs start --post -- storefront 477']);
  expect(saved()).toEqual([]);
  expect(views).toEqual([{ kind: 'session', id: 'rev00001' }]);
});

test('with the tick, the pick is kept as the usual one, and the button says it from then on', async () => {
  const { byTestId, started, saved } = await startable(prDetail(), {
    start: () => failure('cannot fetch pull request #477', 'internal'),
  });
  expect(byTestId('start-review')[0]?.textContent).toBe('Re-review');
  await click(byTestId('review-mode')[0]);
  await click(byTestId('review-mode-always')[0]);
  await click(byTestId('review-mode-post')[0]);
  expect(saved()).toEqual(['prs defaults --review post -- storefront']);
  expect(byTestId('start-review')[0]?.textContent).toBe('Re-review and post');
  await click(byTestId('start-review')[0]);
  expect(started()).toEqual([
    'prs start --post -- storefront 477',
    'prs start --post -- storefront 477',
  ]);
});

test('posting is off, with why, when the project reviews with Codex', async () => {
  const { byTestId } = await startable(prDetail(), { agent: 'codex' });
  await click(byTestId('review-mode')[0]);
  expect(byTestId('review-mode-post')[0]?.hasAttribute('data-disabled')).toBe(true);
  expect(document.body.textContent).toContain(
    'Posting needs Claude; storefront reviews with codex.',
  );
});

test('a live review session of the PR turns Start into Open review, and shows its round', async () => {
  const live = managedRow('rev00009', {
    project: 'storefront',
    review: { pr: 477, round: 2, mode: 'drafts', head: 'abc1234' },
  });
  const { byTestId, views, started } = await startable(prDetail(), { sessions: [live] });
  expect(byTestId('start-review')).toHaveLength(0);
  await click(tab('About'));
  expect(byTestId('review-label')[0]?.textContent).toBe('Review #477 · round 2 · drafts, running');
  await click(byTestId('open-review')[0]);
  expect(views).toEqual([{ kind: 'session', id: 'rev00009' }]);
  expect(started()).toEqual([]);
});

test('an idle review session the author has news since offers Re-review, which asks prs start', async () => {
  const idle = managedRow('rev00009', {
    project: 'storefront',
    review: { pr: 477, round: 1, mode: 'drafts', head: 'abc1234' },
    lastState: { state: 'idle', confidence: 0.95, at: hoursAgo(1), source: 'hook' },
  });
  const { byTestId, started } = await startable(prDetail(), { sessions: [idle] });
  expect(byTestId('open-review')).toHaveLength(0);
  await click(tab('About'));
  expect(byTestId('review-label')[0]?.textContent).toBe('Review #477 · round 1 · drafts');
  await click(byTestId('start-review')[0]);
  // Core opens it again on the same head, or stops it and starts round 2 on the new one.
  expect(started()).toEqual(['prs start --drafts -- storefront 477']);
});

test('a review already running elsewhere is opened, not started again; a failed start says why and can be tried again', async () => {
  const running = await startable(prDetail({ bucket: 'need' }), {
    start: () => envelope({ session: 'rev00007', existing: true, mode: 'drafts' }),
  });
  await click(running.byTestId('start-review')[0]);
  expect(running.views).toEqual([{ kind: 'session', id: 'rev00007' }]);

  document.body.innerHTML = '';
  const failed = await startable(prDetail({ bucket: 'need' }), {
    start: () => failure('cannot fetch pull request #477', 'internal'),
  });
  await click(failed.byTestId('start-review')[0]);
  expect(failed.views).toEqual([]);
  expect(document.body.textContent).toContain('cannot fetch pull request #477');
  expect(failed.byTestId('start-review')).toHaveLength(1);
});

test('posting waits for the project: disabled with Loading project until its agent is known', async () => {
  const { byTestId } = await startable(prDetail(), { agent: undefined });
  await click(byTestId('review-mode')[0]);
  expect(byTestId('review-mode-post')[0]?.hasAttribute('data-disabled')).toBe(true);
  expect(document.body.textContent).toContain('Loading project');
});

test('a review already running the other way is opened, and the screen says how it leaves its comments', async () => {
  const { byTestId, views } = await startable(prDetail(), {
    start: () => envelope({ session: 'rev00007', existing: true, mode: 'drafts' }),
  });
  await click(byTestId('review-mode')[0]);
  await click(byTestId('review-mode-post')[0]);
  expect(views).toEqual([{ kind: 'session', id: 'rev00007' }]);
  expect(document.body.textContent).toContain('so its comments are not posted');

  const posting = await startable(prDetail(), {
    start: () => envelope({ session: 'rev00008', existing: true, mode: 'post' }),
  });
  await click(posting.byTestId('start-review').at(-1));
  expect(document.body.textContent).toContain('so they are not left as drafts');
});

test('a PR that is not for me offers no Start review', async () => {
  const { byTestId } = await startable(prDetail({ bucket: 'other' }));
  expect(byTestId('start-review')).toHaveLength(0);
});

test('a review session run by Codex says only its prompt guards it', async () => {
  const codex = managedRow('rev00010', {
    project: 'storefront',
    agent: 'codex',
    review: { pr: 477, round: 1, mode: 'drafts', head: 'abc1234' },
  });
  const { byTestId } = await startable(prDetail(), { sessions: [codex], agent: 'codex' });
  await click(tab('About'));
  expect(byTestId('review-label')[0]?.textContent).toContain('guarded by its prompt only');
  const claude = managedRow('rev00011', {
    project: 'storefront',
    review: { pr: 477, round: 1, mode: 'drafts', head: 'abc1234' },
  });
  document.body.innerHTML = '';
  const again = await startable(prDetail(), { sessions: [claude] });
  await click(tab('About'));
  expect(again.byTestId('review-label').at(-1)?.textContent).not.toContain('prompt only');
});
