// @vitest-environment happy-dom
import type { PrDetail } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import {
  button,
  click,
  envelope,
  failure,
  hoursAgo,
  managedRow,
  prDetail,
  tab,
} from '@/lib/testing';
import { card, cards, pressKey, search, section, showPr, side, status } from '@/lib/testing/showPr';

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
    'Your comment',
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
      conversation: [
        { author: 'kim-o', mine: false, at: hoursAgo(8), body: 'Nice work on the edge rules' },
        { author: 'ana-r', mine: true, at: hoursAgo(7), body: 'Two notes', verdict: 'changes' },
      ],
    }),
  );
  expect(tab('Comments')?.textContent).toBe('Comments 5');
  for (const words of [
    'cache.ts:40 (old)',
    'cache.test.tsMissing test for the 304 pathOutdated',
    'Nice work on the edge rules',
    'YouAsked for changes',
  ])
    expect(side()).toContain(words);
  expect(side()).not.toContain('Width is part of the key now.');
  await click(document.querySelector<HTMLElement>('[data-group="Resolved"] button') ?? undefined);
  // The newest answer, and that I have not seen it.
  expect(side()).toContain('lee-parkcache.ts:42Width is part of the key now.New');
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
  await click(button('Open again'));
  expect(cards()).toContainEqual(['Comment by You, cache.ts:42', true, true]);
});

test('opened for the answers, it lands on the first new one', async () => {
  await showPr(prDetail, {}, { at: 'answers' });
  await pressKey('Shift');
  expect(cards()[1]).toEqual(['Comment by You, cache.ts:42', true, true]);
});

test('Resolve and Open again ask core and read the PR again; a Bitbucket PR has neither', async () => {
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
  await click(button('Open again'));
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

test('a card says its state and line, who is who, what is new, and ends with the review of the new code', async () => {
  const [thread] = prDetail().threads;
  if (!thread) throw new Error('no thread');
  const { comments } = thread;
  const review = { pr: 477, round: 2, mode: 'drafts' } as never;
  const sessions = [managedRow('rev00002', { project: 'storefront', agent: 'codex', review })];
  const said = {
    ...comments[1],
    body: 'Use `width` and <b>see</b> [this](https://example.test/a)',
  };
  await showPr(
    () =>
      prDetail({
        threads: [
          {
            ...thread,
            resolved: false,
            comments: [comments[0], said] as typeof comments,
            verdict: { state: 'addressed', round: 2, note: 'The key has `width`.' },
          },
        ],
      }),
    {},
    { sessions, agent: 'claude' },
  );
  const shown = card('Comment by You, cache.ts:42');
  expect(shown?.querySelector('header')?.textContent).toBe('AddressedLine 42Resolve');
  const said_ = [...(shown?.querySelectorAll('li') ?? [])];
  expect(said_.map((each) => each.textContent)).toEqual([
    'You9hCache key ignores the image width',
    'LPlee-parkAuthor2hNewUse width and see this',
    'Codex checked the new codeThe key has width.',
  ]);
  expect(said_[1]?.querySelector('code')?.textContent).toBe('width');
  expect(said_[1]?.querySelector('b')).toBeNull();
  expect(said_[1]?.querySelector('a')?.getAttribute('target')).toBe('_blank');
  // The row draws it too, and is one button, so with no link inside.
  const row = document.querySelector('[data-group="Open"] li');
  expect(row?.querySelector('code')?.textContent).toBe('width');
  expect(row?.querySelector('a')).toBeNull();
});
