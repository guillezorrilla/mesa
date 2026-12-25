// @vitest-environment happy-dom
import type { PrList } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { App } from '@/app/App';
import {
  button,
  click,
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
import { cards, showPr, side, status } from '@/lib/testing/showPr';

beforeEach(() => localStorage.clear());

test('About has the description, where it stands, the checks, the bar and the voice', async () => {
  await showPr(
    () =>
      prDetail({
        body: 'Images were read from the origin each time.',
        checkList: [{ name: 'unit tests', state: 'failing' }],
        checks: 'failing',
      }),
    { 'prs voice': () => envelope({ path: '/x/voice.md', text: 'Short, and kind.' }) },
  );
  expect(document.body.textContent).toContain('1 check failing');
  await click(tab('About'));
  for (const words of [
    'Images were read from the origin each time.',
    'feat/edge-image-cache',
    '1 of your 2 comments resolved',
    'unit tests',
    'a score of 7 out of 10',
    'Short, and kind.',
  ])
    expect(side()).toContain(words);
});

test('the lines under the head say what is new, a draft, a conflict, and how it ended', async () => {
  await showPr(prDetail);
  expect(status()).toBe(
    'lee-park pushed 3 commits and replied 2 times since your review 5h ago. 1 of your 2 comments resolved.Read the answers',
  );
  await click(button('Read the answers'));
  expect(cards()[1]).toEqual(['Comment by You, cache.ts:42', true, true]);

  await showPr(() => prDetail({ bucket: 'need' }));
  expect(status()).toBe('');
  await showPr(() => prDetail({ bucket: 'need', draft: true, conflict: true }));
  expect(status()).toContain('It conflicts with main, so it cannot be merged yet.');
  expect(status()).toContain('lee-park still has it as a draft.');
  await showPr(() => prDetail({ bucket: 'done', state: 'merged', conflict: true }));
  expect(status()).toBe('It is merged.');
  await showPr(() => prDetail({ bucket: 'done', state: 'closed' }));
  expect(status()).toBe('It was closed without a merge.');
});

test('my drafts wait on the provider, with the way to finish the review', async () => {
  await showPr(() => prDetail({ drafts: PR_DRAFTS }));
  expect(status()).toContain(
    '2 draft comments are waiting on GitHub. Only you can see them until you finish the review.Finish review',
  );
  expect(side()).toContain('Key on the item id instead?');
  expect(side()).toContain('Review summary');
  await showPr(() => prDetail({ provider: 'bitbucket', drafts: PR_DRAFTS.slice(0, 1) }));
  expect(status()).toContain('1 draft comment is waiting on Bitbucket. Only you can see it');
});

test('Discard asks first, then deletes the draft by its id and reads the PR again', async () => {
  let drafts = PR_DRAFTS;
  const { byTestId, calls } = await showPr(() => prDetail({ drafts }), {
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
  expect(calls.filter((c) => c[2] === 'show')).toHaveLength(2);
  expect(side()).not.toContain('Key on the item id');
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
