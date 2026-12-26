// @vitest-environment happy-dom
import type { PrList } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { App } from '@/app/App';
import {
  button,
  click,
  deferred,
  envelope,
  fakeBridge,
  goToSessions,
  hoursAgo,
  PR_DRAFTS,
  PR_ROWS,
  prDetail,
  prRow,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { cards, commentRow, showPr, side, status } from '@/lib/testing/showPr';
import { NavigateContext } from '@/lib/window/useNavigate';
import type { WorkspaceView } from '@/lib/window/workspaceView';

beforeEach(() => localStorage.clear());

test('About has the description, where it stands, the bar and the voice', async () => {
  await showPr(
    () =>
      prDetail({
        body: 'Images were read from the origin each time.',
      }),
    { 'prs voice': () => envelope({ path: '/x/voice.md', text: 'Short, and kind.' }) },
  );
  await click(tab('About'));
  for (const words of [
    'Images were read from the origin each time.',
    'feat/edge-image-cache',
    '1 of your 2 comments resolved',
    'a score of 7 out of 10',
    'Short, and kind.',
  ])
    expect(side()).toContain(words);
});

test('About names the session behind it as the list does, and opens it', async () => {
  const views: WorkspaceView[] = [];
  const session = { id: 'ho000001', name: 'Tide watch', agent: 'claude', bot: 'tide-scout' };
  const { byTestId } = await showPr(
    () => prDetail({ sessions: [{ ...session, as: 'findings', ended: 'done' }] }),
    {},
    {},
    (screen) => <NavigateContext value={(view) => views.push(view)}>{screen}</NavigateContext>,
  );
  await click(tab('About'));
  const [fact] = byTestId('pr-session');
  expect(fact?.textContent).toBe('Tide scoutDone');
  await click(fact?.querySelector('button') ?? undefined);
  expect(views).toEqual([{ kind: 'session', id: 'ho000001' }]);
});

test('one line shows at a time: the answers until each was gone to, then the next most useful', async () => {
  const [t1, t2, t3] = prDetail().threads;
  if (!t1 || !t2 || !t3) throw new Error('no threads');
  const answer = { author: 'lee-park', mine: false, new: true, at: hoursAgo(1), body: 'Added.' };
  const threads = [t1, { ...t2, answered: true, comments: [...t2.comments, answer] }, t3];
  const finding = { session: 'rev00001', score: 8, at: '2026-12-25T00:00:00Z' };
  const [draft] = PR_DRAFTS;
  const { byTestId } = await showPr(() =>
    prDetail({
      threads,
      conflict: true,
      drafts: draft ? [draft, { ...draft, id: 'D9', finding }] : [],
    }),
  );
  expect(status()).toBe('lee-park answered 2 comments of yoursNext answer, 1 of 2');
  // Gone to from the column first, the second is not the one left.
  await click(commentRow('Added.'));
  expect(status()).toContain('Next answer, 1 of 2');
  await click(button('Next answer, 1 of 2'));
  expect(cards().find(([, , current]) => current)?.[0]).toBe('Comment by You, cache.ts:42');
  expect(status()).toBe('1 finding from the agent to decide on. Only you can see it.Decide');
  // What the line leaves out is said where it belongs.
  expect(byTestId('finish-review')[0]?.textContent).toContain('Finish review1');
  expect(document.querySelector('h1')?.textContent).toContain('Conflicts');

  await showPr(() => prDetail({ threads: [t2], conflict: true }));
  expect(status()).toBe(
    'It conflicts with main. lee-park has to update the branch before it can merge.',
  );
  await showPr(() => prDetail({ threads: [], bucket: 'need' }));
  expect(status()).toBe('');
});

test('beside the title is what I last answered, and what is not plain open', async () => {
  const title = () => document.querySelector('h1')?.textContent?.split('#477')[1];
  const finish = () => {
    const one = document.querySelector('[data-testid="finish-review"]');
    return [one?.textContent, one?.getAttribute('data-variant')];
  };
  const since = { ...prDetail().since, commits: 0, replies: 0 };
  let drafts: typeof PR_DRAFTS = [];
  const answered = { bucket: 'waiting', since, threads: [] } as const;
  await showPr(() => prDetail({ ...answered, threads: [], verdict: 'changes', drafts }));
  expect([title(), finish()]).toEqual(['You asked for changes', ['Change my answer', 'outline']]);
  drafts = PR_DRAFTS;
  await showPr(() => prDetail({ ...answered, threads: [], verdict: 'changes', drafts }));
  expect(finish()).toEqual(['Finish review2 of your drafts to send', 'default']);
  await showPr(() => prDetail({ ...answered, threads: [] }));
  expect([title(), finish()[0]]).toEqual(['You commented', 'Change my answer']);
  // Its author pushed since, which does not hide what I said, and asks for a new answer.
  await showPr(() => prDetail({ provider: 'bitbucket', verdict: 'approved' }));
  expect([title(), finish()]).toEqual(['You approved', ['Finish review', 'default']]);
  await showPr(() => prDetail({ bucket: 'need', draft: true }));
  expect(title()).toBe('Draft');
  await showPr(() => prDetail({ bucket: 'done', state: 'merged', conflict: true }));
  expect(title()).toBe('Merged');
});

test('Discard asks first, then deletes the draft by its id and reads the PR again', async () => {
  let drafts = PR_DRAFTS;
  const { byTestId, calls, asked } = await showPr(() => prDetail({ drafts }), {
    'prs discard': (args) => {
      drafts = drafts.filter((d) => d.id !== args.at(-1));
      return envelope({ id: args.at(-1), receipt: null });
    },
  });
  const confirm = () =>
    document.querySelector<HTMLButtonElement>('[data-testid="confirm-discard-draft"]') ?? undefined;

  // Cancel leaves the draft alone.
  await click(button('Discard'));
  expect(byTestId('discard-draft-dialog')[0]?.textContent).toContain(
    'It is deleted on GitHub and cannot be restored.',
  );
  await click(button('Cancel'));
  expect(calls.some((c) => c[2] === 'discard')).toBe(false);

  await click(button('Discard'));
  await click(confirm());
  expect(calls.find((c) => c[2] === 'discard')?.slice(-3)).toEqual(['storefront', '477', 'D1']);
  expect(asked('show')).toHaveLength(2);
  expect(side()).not.toContain('Key on the item id');
});

test('the kept page shows at once and merges nothing until the pull request is read again', async () => {
  const fresh = deferred();
  const old = prDetail({ title: 'As it was', headSha: 'aaaa111' });
  const now = prDetail({ title: 'As it is', headSha: 'bbbb222' });
  const { byTestId, asked } = await showPr(() => now, {
    'prs show': () => fresh.promise,
    'prs show --kept': () => envelope(old),
    'prs merge': () => envelope({ receipt: null }),
  });
  const page = () => byTestId('pr-screen')[0]?.textContent;
  const off = (id: string) => (byTestId(id)[0] as HTMLButtonElement | undefined)?.disabled;
  expect(page()).toContain('As it was');
  expect(page()).toContain('Refreshing...');
  expect([off('merge-pr'), off('finish-review')]).toEqual([true, true]);
  // Its changes did not wait for it.
  expect(asked('diff')).toHaveLength(1);

  await act(async () => fresh.resolve(envelope(now)));
  expect(page()).toContain('As it is');
  expect(page()).not.toContain('Refreshing...');
  expect([off('merge-pr'), off('finish-review')]).toEqual([false, false]);
  // They were read after the page was opened, so the head that moved before it asks for nothing.
  expect(asked('diff')).toHaveLength(1);
  await click(byTestId('merge-pr')[0]);
  await click(byTestId('confirm-merge-pr')[0]);
  expect(asked('merge')[0]?.join(' ')).toContain('bbbb222');
});

test('opened for the first time, it shows what the list knows and reads the changes beside it', async () => {
  const calls: string[] = [];
  const { bridge } = fakeBridge({
    prs: () =>
      envelope({
        prs: [prRow({ number: 477, title: 'Cache menu images at the edge' })],
        blocked: [],
        problems: [],
        quiet: [],
      } satisfies PrList),
    'prs show': () => new Promise(() => undefined),
    'prs diff': () => {
      calls.push('diff');
      return envelope({ rows: PR_ROWS });
    },
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('nav-reviews')[0]);
  await click(byTestId('pr-row')[0]);
  const head = byTestId('back-to-reviews')[0]?.parentElement?.querySelector('h1')?.textContent;
  expect(head).toBe('Cache menu images at the edge#477');
  expect(document.body.textContent).toContain('Reading the pull request...');
  expect(calls).toEqual(['diff']);
});

test('a PR row opens its screen, which goes back to the list and is there again after', async () => {
  const list: PrList = {
    prs: [
      prRow({
        number: 477,
        title: 'Cache menu images at the edge',
        bucket: 'updated',
        since: { lastWord: hoursAgo(5), commits: 3, replies: 2, resolved: 1, threads: 2 },
      }),
    ],
    blocked: [],
    problems: [],
    quiet: [],
  };
  const { bridge } = fakeBridge({
    prs: () => envelope(list),
    'prs show': () => envelope(prDetail()),
    'prs diff': () => envelope({ rows: PR_ROWS }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('nav-reviews')[0]);
  await click(byTestId('pr-row')[0]);
  expect(byTestId('pr-screen')).toHaveLength(1);
  expect(document.body.textContent).toContain('feat/edge-image-cache -> main');

  const shown = () => byTestId('reviews-screen')[0]?.style.display !== 'none';
  const [kept] = byTestId('pr-screen');
  await goToSessions();
  expect(shown()).toBe(false);
  await click(byTestId('nav-reviews')[0]);
  expect([shown(), byTestId('pr-screen')[0] === kept]).toEqual([true, true]);
  await click(byTestId('back-to-reviews')[0]);
  expect(byTestId('pr-screen')).toHaveLength(0);
  expect(byTestId('pr-row')).toHaveLength(1);
});
