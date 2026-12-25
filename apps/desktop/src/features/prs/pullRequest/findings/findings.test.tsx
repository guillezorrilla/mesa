// @vitest-environment happy-dom
import type { DiffRow, PrDraft } from '@mesa/core';
import { act } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import {
  button,
  click,
  diffMeta,
  envelope,
  failure,
  fill,
  labelled,
  managedRow,
  PR_DRAFTS,
  prDetail,
  press,
  radio,
  toastTexts,
} from '@/lib/testing';
import { box, card, frame, inside, pressKey, showPr, side, sinceDiff } from '@/lib/testing/showPr';

beforeEach(() => localStorage.clear());
afterEach(() => vi.useRealTimers());

const [DRAFT] = PR_DRAFTS as [PrDraft, PrDraft];
const by = { session: 'rev00001', score: 9, at: '2026-12-25T00:00:00Z' };
const found = (id: string, over: Partial<PrDraft> = {}): PrDraft => ({
  ...DRAFT,
  id,
  body: 'Hits never resets',
  finding: by,
  ...over,
});
const F1 = found('F1', { line: 41 });
const F2 = found('F2', { path: 'test/edge/cache.test.ts', line: 1, body: 'No 200 case' });
const agent = 'claude';
const group = () => side().split('Open')[0] ?? '';

test('a finding has its own card with its score, and Keep makes it my comment', async () => {
  let kept = false;
  const { asked } = await showPr(
    () => prDetail({ drafts: [kept ? { ...F1, finding: undefined } : F1] }),
    {
      'prs keep': () => {
        kept = true;
        return envelope({ id: 'F1', receipt: null });
      },
    },
    { agent },
  );
  const finding = () => card('Finding, cache.ts:41');
  expect(finding()?.textContent).toContain('Claude found this');
  expect(finding()?.textContent).toContain('sure 9 of 10');
  expect(card('Your draft, cache.ts:41')).toBeNull();
  await click(inside(finding(), 'Keep as my comment'));
  expect(asked('keep')).toEqual([['--', 'storefront', '477', 'F1']]);
  expect(finding()).toBeNull();
  expect(card('Your draft, cache.ts:41')).not.toBeNull();
});

test('a finding is edited in its place, and Discard asks first', async () => {
  const { asked, byTestId } = await showPr(() => prDetail({ drafts: [F1] }), {
    'prs edit-draft': () => envelope({ id: 'F1', receipt: null }),
    'prs discard': () => envelope({ id: 'F1' }),
  });
  await click(inside(card('Finding, cache.ts:41'), 'Edit'));
  await fill(box('Edit finding on cache.ts:41'), 'Reset it');
  await press(box('Edit finding on cache.ts:41'), 'Enter', { metaKey: true });
  expect(asked('edit-draft')).toEqual([['--text=Reset it', '--', 'storefront', '477', 'F1']]);
  await click(inside(card('Finding, cache.ts:41'), 'Discard'));
  expect(asked('discard')).toEqual([]);
  expect(byTestId('discard-draft-dialog')[0]?.textContent).toContain('Discard this finding?');
  await click(byTestId('confirm-discard-draft')[0]);
  expect(asked('discard')).toHaveLength(1);
});

test('the column groups them, one held back too, and Keep all says which was not kept', async () => {
  const held = found('H1', { line: 42, body: 'Width twice', finding: { ...by, head: 'old1' } });
  const same = found('H2', { line: 40, body: 'Name it', finding: { ...by, head: 'new1' } });
  const answer = found('F3', { line: 41, replyTo: 'F1', body: 'And here' });
  const { asked, byTestId } = await showPr(
    () =>
      prDetail({
        headSha: 'new1',
        drafts: [answer, F1, PR_DRAFTS[1] as PrDraft],
        heldBack: [held, same],
      }),
    {
      'prs keep': (args) =>
        args.at(-1) === 'H2'
          ? failure('GitHub did not take it', 'usage')
          : envelope({ id: 'x', receipt: null }),
    },
    { agent },
  );
  expect(group()).toContain('From Claude, for you to decide');
  expect(group()).toContain('Your drafts');
  const old = card('Finding, cache.ts:42')?.textContent;
  expect(old).toContain('Not sent with your last review');
  expect(old).toContain('line 42 may be other code now');
  await click(button('Keep all'));
  // What another answers goes first, and one whose lines may have moved is not among them.
  expect(asked('keep').map((args) => args.at(-1))).toEqual(['H2', 'F1', 'F3']);
  await click(inside(card('Finding, cache.ts:42'), 'Keep as my comment'));
  expect(asked('keep').at(-1)?.at(-1)).toBe('H1');
  expect(toastTexts(byTestId)).toContain('1 of 3 findings were not kept: GitHub did not take it');
});

test('a finding names the agent that wrote it, also when the project has another now', async () => {
  const codex = found('F6', { line: 42, finding: { ...by, agent: 'codex' } });
  await showPr(() => prDetail({ drafts: [F1, codex] }), {}, { agent });
  expect(card('Finding, cache.ts:42')?.textContent).toContain('Codex found this');
  // From before Mesa kept who wrote it.
  expect(card('Finding, cache.ts:41')?.textContent).toContain('Claude found this');
  expect(group()).toContain('From Claude and Codex, for you to decide');
});

test('the bar counts the findings with the comments, and its arrows go through them', async () => {
  const inThread = found('F4', { line: 42, replyTo: 'T1' });
  const mine = { ...DRAFT, line: 41 };
  let drafts = [F2, F1, inThread, mine];
  const { byTestId } = await showPr(() => prDetail({ drafts }), {
    'prs discard': () => {
      drafts = drafts.filter((draft) => draft !== F1);
      return envelope({ id: 'F1' });
    },
  });
  expect(document.body.textContent).toContain('6 comments');
  const at = () => document.querySelector('article[aria-current]')?.getAttribute('aria-label');
  const seen = [];
  for (let i = 0; i < 6; i++) {
    await pressKey('n');
    seen.push(at());
  }
  expect(seen).toEqual([
    'Comment by kim-o, cache.ts:40 (old)',
    'Finding, cache.ts:41',
    'Your draft, cache.ts:41',
    'Comment by You, cache.ts:42',
    'Comment by You, cache.test.ts',
    'Finding, cache.test.ts:1',
  ]);
  expect(document.body.textContent).toContain('6 of 6 comments');
  await pressKey('p');
  expect(at()).toBe('Comment by You, cache.test.ts');

  // One discarded is gone, and the next is the one that was after it.
  for (let i = 0; i < 3; i++) await pressKey('p');
  expect(at()).toBe('Finding, cache.ts:41');
  await click(inside(card('Finding, cache.ts:41'), 'Discard'));
  await click(byTestId('confirm-discard-draft')[0]);
  expect(card('Finding, cache.ts:41')).toBeNull();
  await pressKey('n');
  expect(at()).toBe('Your draft, cache.ts:41');
});

test('a finding that answers a thread is decided on in it', async () => {
  await showPr(() => prDetail({ drafts: [found('F4', { line: 42, replyTo: 'T1' })] }));
  const thread = card('Comment by You, cache.ts:42');
  // Open for it, though it is resolved.
  expect(inside(thread, 'Keep as my comment')).toBeDefined();
});

test('Decide lands on the first in the diff, and Finish review leads there too', async () => {
  const current = () => document.querySelector('article[aria-current]')?.getAttribute('aria-label');
  const { byTestId } = await showPr(() => prDetail({ drafts: [F2, F1] }), {}, { at: 'decide' });
  await frame();
  expect(current()).toBe('Finding, cache.ts:41');
  // On to another, for the dialog to come back from.
  await click(document.querySelectorAll<HTMLElement>('[role="tabpanel"] li [aria-labelledby]')[1]);
  expect(current()).toBe('Finding, cache.test.ts:1');
  await click(byTestId('finish-review')[0]);
  const dialog = () => byTestId('finish-review-dialog')[0];
  expect(dialog()?.textContent).toContain('2 findings from the agent are not decided yet');
  await click(inside(dialog(), 'Look at them'));
  expect(dialog()).toBeUndefined();
  expect(current()).toBe('Finding, cache.ts:41');
});

const SINCE_ROWS: DiffRow[] = [
  diffMeta('diff --git a/src/edge/cache.ts b/src/edge/cache.ts'),
  diffMeta('@@ -42 +42 @@'),
  { kind: 'change', left: 'key(it)', right: 'key(item, width)', oldLine: 42, newLine: 42 },
];

test('since my review, one on an old line is decided on in all the changes', async () => {
  await showPr(
    () =>
      prDetail({
        reviewed: { commit: 'a1', moved: true },
        drafts: [found('F5', { line: 42, side: 'old' })],
      }),
    { 'prs diff': sinceDiff(SINCE_ROWS) },
  );
  expect(card('Finding, cache.ts:42 (old)')).toBeNull();
  await click(button('Decide'));
  await frame();
  expect(radio('All changes')?.getAttribute('aria-checked')).toBe('true');
  expect(card('Finding, cache.ts:42 (old)')?.hasAttribute('aria-current')).toBe(true);
});

test('findings come while the review session works', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  let drafts: PrDraft[] = [];
  const session = managedRow('rev00001', {
    project: 'storefront',
    review: { pr: 477, round: 1, mode: 'drafts' } as never,
  });
  await showPr(() => prDetail({ drafts }), {}, { sessions: [session] });
  expect(labelled('Comment on line 41')).toBeDefined();
  expect(card('Finding, cache.ts:41')).toBeNull();
  drafts = [F1];
  await act(async () => void (await vi.advanceTimersByTimeAsync(10_500)));
  expect(card('Finding, cache.ts:41')).not.toBeNull();
});
