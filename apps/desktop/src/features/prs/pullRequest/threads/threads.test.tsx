// @vitest-environment happy-dom
import type { PrDetail } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { button, click, envelope, failure, hoursAgo, prDetail, tab } from '@/lib/testing';
import { cards, pressKey, search, section, showPr, side, status } from '@/lib/testing/showPr';

beforeEach(() => localStorage.clear());

test('each thread is under its line of its side, the resolved and outdated ones folded', async () => {
  await showPr(prDetail);
  expect(cards()).toEqual([
    ['Comment by kim-o, cache.ts:40 (old)', true, false],
    ['Comment by You, cache.ts:42', false, false],
    // On no line any more: above the file's own, with its place.
    ['Comment by You, cache.test.ts', false, false],
  ]);
  const text = section('src/edge/cache.ts')?.textContent ?? '';
  const order = [
    'const ttl = 30;',
    'Someone else asks',
    'let hits',
    'key(item, width)',
    'Cache key',
  ];
  expect(
    order.map((words) => text.indexOf(words)).every((at, i, all) => at > (all[i - 1] ?? 0)),
  ).toBe(true);
  expect(section('test/edge/cache.test.ts')?.textContent).toContain('Outdated');
});

test('N and P step through every thread, opening it, and typing N in the search moves nothing', async () => {
  await showPr(prDetail);
  const at = () => cards().findIndex(([, , selected]) => selected);
  await pressKey('n');
  expect(at()).toBe(0);
  await pressKey('n');
  expect(at()).toBe(1);
  expect(cards()[1]?.[1]).toBe(true);
  expect(document.body.textContent).toContain('2 of 3 comments');
  await pressKey('p');
  await pressKey('p');
  expect(at()).toBe(2);
  await pressKey('n', search() ?? undefined);
  expect(at()).toBe(2);
});

test('the column lists every comment, and pressing one opens it on its line', async () => {
  await showPr(() =>
    prDetail({
      conversation: [{ author: 'kim-o', at: hoursAgo(8), body: 'Nice work on the edge rules' }],
    }),
  );
  expect(tab('Comments')?.textContent).toBe('Comments 4');
  for (const words of [
    'cache.ts:40 (old)',
    'cache.test.tsOutdated',
    'Missing test for the 304 path',
    'Nice work on the edge rules',
  ])
    expect(side()).toContain(words);
  expect(side()).not.toContain('Cache key ignores');
  await click(document.querySelector<HTMLElement>('[data-group="Resolved"] button') ?? undefined);
  expect(side()).toContain('1 reply, new since you wrote');
  await click(
    document.querySelector<HTMLElement>('[data-group="Resolved"] li button') ?? undefined,
  );
  expect(cards()[1]).toEqual(['Comment by You, cache.ts:42', true, true]);
});

test('a thread on a file the diff does not have opens in the column', async () => {
  const [first] = prDetail().threads;
  if (!first) throw new Error('no thread');
  await showPr(() => prDetail({ threads: [{ ...first, path: 'docs/edge.md', resolved: false }] }));
  expect(cards()).toEqual([]);
  await pressKey('n');
  expect(document.querySelector('[role="tabpanel"] article')?.textContent).toContain(
    'Width is part of the key now.',
  );
});

test('an answer that a later read brings is landed on, over the diff of the new head', async () => {
  // The copy kept from an earlier visit, then what the provider says now.
  const old = prDetail({ headSha: 'a' });
  old.threads = old.threads.map((thread) => ({ ...thread, answered: false }));
  let pr = old;
  const { calls } = await showPr(() => pr, {}, { at: 'answers' });
  expect(cards().some(([, , current]) => current)).toBe(false);
  const diffs = () => calls.filter((c) => c[2] === 'diff').length;
  const before = diffs();
  pr = prDetail({ headSha: 'b' });
  await click(button('Resolve'));
  await pressKey('Shift');
  expect(cards().filter(([, , current]) => current)).toEqual([
    ['Comment by You, cache.ts:42', true, true],
  ]);
  expect(diffs()).toBe(before + 1);
});

test('a thread that could not be opened again stays as it was', async () => {
  await showPr(
    () => prDetail(),
    { 'prs resolve': () => failure('gh timed out', 'unavailable') },
    { at: 'answers' },
  );
  await pressKey('Shift');
  await click(button('Reopen'));
  expect(cards()).toContainEqual(['Comment by You, cache.ts:42', true, true]);
});

test('opened for the answers, it lands on the first new one', async () => {
  await showPr(prDetail, {}, { at: 'answers' });
  await pressKey('Shift');
  expect(cards()[1]).toEqual(['Comment by You, cache.ts:42', true, true]);
});

test('Resolve and Reopen ask core and read the PR again; a Bitbucket PR has neither', async () => {
  const { calls } = await showPr(prDetail, {
    'prs resolve': (args) =>
      envelope({ thread: args.at(-1), resolved: !args.includes('--reopen'), receipt: null }),
  });
  await click(button('Resolve'));
  expect(calls.find((c) => c[2] === 'resolve')?.slice(-4)).toEqual([
    '--',
    'storefront',
    '477',
    'T3',
  ]);
  await click(button('Reopen'));
  expect(calls.filter((c) => c[2] === 'resolve').at(-1)).toContain('--reopen');
  expect(calls.filter((c) => c[2] === 'show')).toHaveLength(3);

  document.body.innerHTML = '';
  await showPr(() => prDetail({ provider: 'bitbucket' }));
  expect(button('Resolve')).toBeUndefined();
});

test("a re-review's verdicts label my threads and count; without them, resolved counts", async () => {
  const base = prDetail();
  const [t1, t2] = base.threads as [PrDetail['threads'][0], PrDetail['threads'][0]];
  await showPr(() =>
    prDetail({
      threads: [
        { ...t1, verdict: { state: 'partly', round: 2 } },
        { ...t2, verdict: { state: 'not', round: 2 } },
      ],
    }),
  );
  expect(status()).toContain('1 of your 2 comments addressed or partly');
  const text = document.querySelector('[data-testid="pr-screen"]')?.textContent ?? '';
  expect(text).toContain('Partly addressed');
  expect(text).toContain('Not addressed');

  // A thread the re-review left unjudged counts by its resolved state.
  await showPr(() =>
    prDetail({ threads: [t1, { ...t2, verdict: { state: 'partly', round: 2 } }] }),
  );
  expect(status()).toContain('2 of your 2 comments addressed or partly');

  await showPr(prDetail);
  expect(status()).toContain('1 of your 2 comments resolved');
});
