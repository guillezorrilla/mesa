// @vitest-environment happy-dom
import type { DiffRow, PrDetail, PrSince } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import {
  button,
  click,
  diffMeta,
  envelope,
  hoursAgo,
  PR_ROWS,
  prDetail,
  press,
} from '@/lib/testing';
import {
  cards,
  changesChoices,
  commentRow,
  files,
  pressKey,
  showChanges,
  showPr,
  side,
  sinceDiff,
  status,
  which,
} from '@/lib/testing/showPr';
import type { PrLanding } from '@/lib/window/workspaceView';

beforeEach(() => localStorage.clear());

/** What came after my review: one line, with a thread on it. */
const NEW_ROWS: DiffRow[] = [
  diffMeta('diff --git a/src/edge/cache.ts b/src/edge/cache.ts'),
  diffMeta('@@ -40,3 +40,3 @@'),
  { kind: 'context', left: 'const ttl = 60;', right: 'const ttl = 60;', oldLine: 40, newLine: 40 },
  { kind: 'context', left: 'let hits = 0;', right: 'let hits = 0;', oldLine: 41, newLine: 41 },
  { kind: 'change', left: 'key(it)', right: 'key(item, width)', oldLine: 42, newLine: 42 },
];
/** The screen on a next round, whose changes since my review are `since`; which changes it asked for. */
async function nextRound(
  since: Partial<PrSince> = {},
  over: Partial<PrDetail> = {},
  at?: PrLanding,
) {
  const { calls } = await showPr(
    () => prDetail({ reviewed: { commit: 'a1', moved: true }, ...over }),
    {
      'prs diff': sinceDiff(since.commits === null ? PR_ROWS : NEW_ROWS, { commits: 2, ...since }),
    },
    { at },
  );
  return () => calls.filter((c) => c[2] === 'diff').map((c) => c.includes('--since-review'));
}

test.each(['github', 'bitbucket'] as const)(
  'a next round on %s opens on all the changes, marks the new ones, and has those alone too',
  async (provider) => {
    const pushed = hoursAgo(3);
    const asked = await nextRound(
      {},
      { provider, since: { ...prDetail().since, pushed }, threads: prDetail().threads.slice(1) },
    );
    expect(asked()).toEqual([false, true]);
    expect(which()).toBe('All changes 2 files');
    expect(status()).toBe('');
    expect(files()).toContain('cache.tsNew1+2 -2M');
    expect(files()).toContain('cache.test.ts1+1 -0A');
    // Git's count, not the provider's three.
    expect((await changesChoices()).map((choice) => choice.textContent)).toEqual([
      'All changesEverything in this pull request, 2 files',
      'New since your review1 file, 2 commits by lee-park, 3h ago',
    ]);
    await press(document.activeElement ?? document.body, 'Escape');

    await showChanges('New since your review');
    expect(asked()).toEqual([false, true]);
    expect(which()).toBe('New since your review 1 file');
    expect(status()).toBe(
      'Only what lee-park changed since your review, 1 of 2 filesShow all changes',
    );
    expect(files()).toEqual(['src/edge', 'cache.ts+1 -1M']);
    await click(button('Show all changes'));
    expect(which()).toBe('All changes 2 files');
    expect(status()).toBe('');
  },
);

test('See what changed lands on the new changes, whose keys walk their own comments', async () => {
  await nextRound({}, {}, 'changed');
  expect(which()).toBe('New since your review 1 file');
  // The old line of another's comment is the base's, which is not on the left here.
  expect(cards()).toEqual([['Comment by You, cache.ts:42', false, false]]);
  await pressKey('n');
  await pressKey('n');
  expect(cards()).toEqual([['Comment by You, cache.ts:42', true, true]]);
  expect(document.body.textContent).toContain('1 of 1 comment');
  await showChanges('All changes');
  expect(cards()).toHaveLength(3);
});

test('a comment the shorter diff does not have is in the column, and goes to it in all', async () => {
  await nextRound({}, {}, 'changed');
  expect(side()).toContain('Missing test for the 304 path');
  await click(commentRow('Someone else asks'));
  await pressKey('Shift');
  expect(which()).toBe('All changes 2 files');
  expect(cards()[0]).toEqual(['Comment by kim-o, cache.ts:40 (old)', true, true]);
});

test('a comment pressed while the changes are read waits for them, and stays on the shorter diff', async () => {
  let answer = () => {};
  const read = new Promise<void>((resolve) => {
    answer = resolve;
  });
  const since = { commit: 'a1', gone: false, commits: 2 };
  await showPr(
    () => prDetail({ reviewed: { commit: 'a1', moved: true } }),
    { 'prs diff': () => read.then(() => envelope({ rows: NEW_ROWS, since })) },
    { at: 'changed' },
  );
  await click(document.querySelector<HTMLElement>('[data-group="Resolved"] button') ?? undefined);
  const mine = commentRow('cache.ts:42');
  expect(mine).toBeDefined();
  await click(mine);
  expect(cards()).toEqual([]);
  answer();
  await pressKey('Shift');
  await pressKey('Shift');
  expect(which()).toBe('New since your review 1 file');
  expect(cards()).toEqual([['Comment by You, cache.ts:42', true, true]]);
});

test('what is new since an earlier review is not taken for what is new since the last', async () => {
  await showPr(() => prDetail({ reviewed: { commit: 'b2', moved: true } }), {
    'prs diff': sinceDiff(NEW_ROWS, { commit: 'a1', commits: 2 }),
  });
  expect(which()).toBe('All changes 2 files');
  expect(files().join()).not.toContain('New');
});

test('when what is new cannot be told, all the changes show with no marks, and why', async () => {
  const threads = prDetail().threads.slice(1);
  await nextRound({ gone: true, commits: null }, { bucket: 'waiting', threads }, 'changed');
  expect(which()).toBeUndefined();
  expect(cards()).toHaveLength(2);
  expect(files().join()).not.toContain('New');
  expect(status()).toBe('The commit you reviewed is gone, so these are all the changes.');
  await nextRound({ commits: null, problem: 'cannot fetch main: timed out' }, { threads });
  expect(status()).toContain('as Mesa could not compare: cannot fetch main: timed out.');
});
