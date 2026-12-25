// @vitest-environment happy-dom
import type { DiffRow, PrDetail, PrDraft } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import {
  button,
  click,
  deferred,
  diffMeta,
  envelope,
  failure,
  fill,
  labelled,
  PR_DRAFTS,
  PR_ROWS,
  pointer,
  prDetail,
  press,
  radio,
  toastTexts,
} from '@/lib/testing';
import { shownEditor } from '@/lib/testing/editor';
import { box, card, inside, showPr, sinceDiff } from '@/lib/testing/showPr';

beforeEach(() => localStorage.clear());

const [DRAFT] = PR_DRAFTS as [PrDraft, PrDraft];
const REFUSED =
  'GitHub did not take a comment on src/edge/cache.ts:42; comment on lines its diff shows';
const boxes = () =>
  [...document.querySelectorAll('textarea')].map((each) => each.getAttribute('aria-label'));
const save = (name: string) => press(box(name), 'Enter', { metaKey: true });
const shiftClick = (name: string) => {
  const plus = labelled(name);
  const event = new MouseEvent('click', { bubbles: true, shiftKey: true });
  return act(async () => void plus?.dispatchEvent(event));
};

test('a plus on a new or an old line writes a draft there, and Shift takes several lines', async () => {
  let drafts: PrDetail['drafts'] = [];
  const { asked } = await showPr(() => prDetail({ drafts }), {
    'prs draft': () => {
      drafts = [{ ...DRAFT, from: 41, body: 'One key for both?' }];
      return envelope({ ...drafts[0], receipt: null });
    },
  });
  await click(labelled('Comment on line 41'));
  await fill(box('Comment on line 41'), 'One key for both?');
  await shiftClick('Comment on line 42');
  expect(boxes()).toEqual(['Comment on lines 41-42']);
  expect(box('Comment on lines 41-42')?.value).toBe('One key for both?');
  await save('Comment on lines 41-42');
  expect(asked('draft')).toEqual([
    [
      '--text=One key for both?',
      '--path=src/edge/cache.ts',
      '--line=42',
      '--from=41',
      '--side=new',
      '--',
      'storefront',
      '477',
    ],
  ]);
  expect(boxes()).toEqual([]);
  expect(card('Your draft, cache.ts:41-42')?.textContent).toContain('Draft, only you see it');

  await click(labelled('Comment on line 40 (old)'));
  await fill(box('Comment on line 40 (old)'), 'Why 30?');
  await save('Comment on line 40 (old)');
  expect(asked('draft')[1]).toEqual(expect.arrayContaining(['--line=40', '--side=old']));
});

test('a drag over the pluses takes its lines', async () => {
  await showPr(prDetail);
  await pointer(labelled('Comment on line 40') as HTMLElement, 'pointerdown');
  await pointer(labelled('Comment on line 42')?.parentElement as HTMLElement, 'pointerover');
  await pointer(window, 'pointerup');
  expect(boxes()).toEqual(['Comment on lines 40-42']);
});

test('a refused save says why and keeps the words, which come back with the screen', async () => {
  await showPr(prDetail, { 'prs draft': () => failure(REFUSED, 'usage') });
  await click(labelled('Comment on line 42'));
  await fill(box('Comment on line 42'), 'Half a thought');
  await save('Comment on line 42');
  expect(document.body.textContent).toContain(REFUSED);
  expect(box('Comment on line 42')?.value).toBe('Half a thought');
  // Another one begun does not take its place.
  await click(labelled('Comment on line 41'));
  expect(boxes()).toEqual(['Comment on line 41', 'Comment on line 42']);

  await showPr(prDetail);
  expect(box('Comment on line 42')?.value).toBe('Half a thought');
  // Esc puts it away with its words, and Cancel drops them.
  await press(box('Comment on line 42'), 'Escape');
  expect(box('Comment on line 42')).toBeNull();
  await click(labelled('Comment on line 42'));
  expect(box('Comment on line 42')?.value).toBe('Half a thought');
  await click(inside(box('Comment on line 42')?.closest('div') ?? null, 'Cancel'));
  await click(labelled('Comment on line 42'));
  expect(box('Comment on line 42')?.value).toBe('');
});

test('a comment on a file that left the changes is still there to finish', async () => {
  await showPr(prDetail);
  await click(labelled('Comment on line 1'));
  await fill(box('Comment on line 1'), 'And the 200?');
  await showPr(prDetail, { 'prs diff': () => envelope({ rows: PR_ROWS.slice(0, 5) }) });
  expect(box('Comment on line 1')?.value).toBe('And the 200?');
  expect(document.body.textContent).toContain('test/edge/cache.test.ts, line 1');
});

test('a reply is a draft in its thread', async () => {
  let drafts: PrDetail['drafts'] = [];
  const { asked } = await showPr(() => prDetail({ drafts }), {
    'prs draft': () => {
      drafts = [{ ...DRAFT, line: 40, side: 'old', body: 'A minute.', replyTo: 'T3' }];
      return envelope({ ...drafts[0], receipt: null });
    },
  });
  const thread = () => card('Comment by kim-o, cache.ts:40 (old)');
  await click(inside(thread(), 'Reply'));
  await fill(box('Reply on cache.ts:40 (old)'), 'A minute.');
  await save('Reply on cache.ts:40 (old)');
  expect(asked('draft')).toEqual([
    ['--text=A minute.', '--reply-to=T3', '--', 'storefront', '477'],
  ]);
  expect(thread()?.textContent).toContain('Draft, only you see it');
  expect(thread()?.textContent).toContain('A minute.');
  expect(thread()?.contains(card('Your draft, cache.ts:40 (old)'))).toBe(true);
});

test('a draft is edited where it is, a finding is not a draft of mine, and Discard asks', async () => {
  let body = 'Key on the item id instead?';
  const finding = { session: 'rev00001', score: 8, at: '2026-12-25T00:00:00Z' };
  const drafts = (): PrDetail['drafts'] => [
    { ...DRAFT, body },
    { ...DRAFT, id: 'F1', line: 41, body: 'Hits never resets', finding },
  ];
  const { byTestId, asked } = await showPr(() => prDetail({ drafts: drafts() }), {
    'prs edit-draft': (args) => {
      body = args.find((arg) => arg.startsWith('--text='))?.slice(7) ?? '';
      return envelope({ id: 'D1', receipt: null });
    },
  });
  const mine = () => card('Your draft, cache.ts:42');
  expect(card('Your draft, cache.ts:41')).toBeNull();
  await click(inside(mine(), 'Edit'));
  expect(box('Edit draft on cache.ts:42')?.value).toBe('Key on the item id instead?');
  await fill(box('Edit draft on cache.ts:42'), 'Key on the id?');
  await save('Edit draft on cache.ts:42');
  expect(asked('edit-draft')).toEqual([['--text=Key on the id?', '--', 'storefront', '477', 'D1']]);
  expect(mine()?.textContent).toContain('Key on the id?');
  await click(inside(mine(), 'Discard'));
  expect(byTestId('discard-draft-dialog')).toHaveLength(1);
});

test('a line of the whole file takes a comment, and a refused one says so there', async () => {
  const { asked } = await showPr(prDetail, {
    'prs file': () => envelope({ path: 'src/edge/cache.ts', text: 'a\nb\nc\n' }),
    'prs draft': () => failure(REFUSED, 'usage'),
  });
  await click(
    document.querySelector<HTMLElement>(
      'section[aria-label="src/edge/cache.ts"] [aria-label="Open file"]',
    ) ?? undefined,
  );
  const { editor } = await shownEditor();
  await act(async () => editor.setPosition({ lineNumber: 2, column: 1 }));
  await click(button('Comment on line 2'));
  await fill(box('Comment on line 2'), 'Is b used?');
  await save('Comment on line 2');
  expect(asked('draft')[0]).toEqual(expect.arrayContaining(['--line=2', '--side=new']));
  expect(document.querySelector('[data-testid="whole-file"]')?.textContent).toContain(REFUSED);
  expect(box('Comment on line 2')?.value).toBe('Is b used?');
});

const confirm = (byTestId: (id: string) => HTMLElement[]) =>
  byTestId('confirm-finish-review')[0] as HTMLButtonElement;
const choose = (byTestId: (id: string) => HTMLElement[], id: string) =>
  click(byTestId(`choice-${id}`)[0]);

test('Finish review says what goes and what stays, and warns of a failing check on an approval', async () => {
  const finding = { session: 'rev00001', score: 8, at: '2026-12-25T00:00:00Z' };
  const pr = prDetail({
    drafts: [...PR_DRAFTS, { ...DRAFT, id: 'F1', finding }],
    checks: 'failing',
    checkList: [{ name: 'unit tests', state: 'failing' }],
  });
  const { byTestId } = await showPr(() => pr, {}, { at: 'finish' });
  const words = () => byTestId('finish-review-dialog')[0]?.textContent;
  expect(words()).toContain('Sends 2 comments to GitHub in your name.');
  expect(words()).toContain('1 finding from the agent is not decided yet and will not be sent.');
  expect(words()).not.toContain('1 check fails');
  await choose(byTestId, 'approve');
  expect(words()).toContain('1 check fails on what you approve.');
  expect(confirm(byTestId).textContent).toBe('Approve');
});

test('with nothing to send only an approval goes', async () => {
  const { byTestId } = await showPr(prDetail);
  await click(byTestId('finish-review')[0]);
  expect(confirm(byTestId).disabled).toBe(true);
  await fill(box('Your words'), 'Reads well');
  expect(confirm(byTestId).disabled).toBe(false);
  await fill(box('Your words'), '');
  await choose(byTestId, 'approve');
  expect(confirm(byTestId).disabled).toBe(false);
});

test('a finish that fails keeps the words and says why; once sent the screen has the verdict', async () => {
  let sent = false;
  let fails = true;
  const { byTestId, asked } = await showPr(
    () =>
      sent
        ? prDetail({ bucket: 'waiting', verdict: 'changes' })
        : prDetail({ drafts: PR_DRAFTS.slice(0, 1) }),
    {
      'prs finish': () => {
        if (fails)
          return failure('The review was not sent, and your drafts are still pending', 'internal');
        sent = true;
        return envelope({
          verdict: 'changes',
          text: true,
          comments: 1,
          heldBack: 0,
          receipt: null,
        });
      },
    },
  );
  await click(byTestId('finish-review')[0]);
  await choose(byTestId, 'changes');
  await fill(box('Your words'), 'Two things to fix');
  await click(confirm(byTestId));
  expect(byTestId('finish-review-dialog')[0]?.textContent).toContain(
    'your drafts are still pending',
  );
  await click(button('Not yet'));
  await click(byTestId('finish-review')[0]);
  expect(box('Your words')?.value).toBe('Two things to fix');
  fails = false;
  await choose(byTestId, 'changes');
  await click(confirm(byTestId));
  expect(asked('finish')[1]).toEqual([
    '--as=changes',
    '--text=Two things to fix',
    `--head=${prDetail().headSha}`,
    '--',
    'storefront',
    '477',
  ]);
  expect(byTestId('finish-review-dialog')).toHaveLength(0);
  expect(toastTexts(byTestId)).toContain('Requested changes on #477, with 1 comment');
  expect(byTestId('pr-status')[0]?.textContent).toContain(
    'You asked for changes. Nothing new since',
  );
  await click(byTestId('finish-review')[0]);
  expect(box('Your words')?.value).toBe('');
});

test('a finish is of the head it opened with: once the branch moves nothing goes, and it leads to what is new', async () => {
  let headSha = prDetail().headSha;
  const { byTestId, asked } = await showPr(
    () => prDetail({ headSha, reviewed: { commit: 'a1', moved: headSha !== prDetail().headSha } }),
    {
      'prs diff': sinceDiff([]),
      'prs finish': () => {
        headSha = '99aa88bb77cc';
        return failure('#477 has new commits since you read it, so nothing was sent', 'usage');
      },
    },
  );
  await click(byTestId('finish-review')[0]);
  await choose(byTestId, 'approve');
  await fill(box('Your words'), 'Looks right');
  await click(confirm(byTestId));
  expect(asked('finish')[0]).toContain(`--head=${prDetail().headSha}`);
  expect(byTestId('finish-review-dialog')[0]?.textContent).toContain('so nothing was sent');
  await click(button('See what is new'));
  expect(byTestId('finish-review-dialog')).toHaveLength(0);
  expect(radio('Since your review')?.getAttribute('aria-checked')).toBe('true');
  // Opened again it is of the new head, and the words are still there.
  await click(byTestId('finish-review')[0]);
  expect(box('Your words')?.value).toBe('Looks right');
  await choose(byTestId, 'approve');
  await click(confirm(byTestId));
  expect(asked('finish')[1]).toContain('--head=99aa88bb77cc');
});

/** The changes since my review: a line of them, 7, is as in the base, so all the changes lack it. */
const SINCE_ROWS: DiffRow[] = [
  diffMeta('diff --git a/src/edge/cache.ts b/src/edge/cache.ts'),
  diffMeta('@@ -7 +7 @@'),
  { kind: 'change', left: 'let ttl;', right: 'const ttl = 1;', oldLine: 7, newLine: 7 },
  diffMeta('@@ -42 +42 @@'),
  { kind: 'change', left: 'key(it)', right: 'key(item, width)', oldLine: 42, newLine: 42 },
];
const nextRound = () =>
  showPr(() => prDetail({ reviewed: { commit: 'a1', moved: true } }), {
    'prs diff': sinceDiff(SINCE_ROWS),
    'prs draft': () => envelope({ ...DRAFT, receipt: null }),
  });

test('since my review, an old line takes no comment and leads to all the changes', async () => {
  const { asked } = await nextRound();
  expect(labelled('Comment on line 42 (old)')).toBeUndefined();
  await click(labelled('Why no comment on line 42 (old)'));
  expect(document.body.textContent).toContain('A comment on an old line needs All changes.');
  expect(boxes()).toEqual([]);
  await click(button('Show all changes'));
  expect(radio('All changes')?.getAttribute('aria-checked')).toBe('true');
  // One begun there is not on the old line of the same number here.
  await click(labelled('Comment on line 42 (old)'));
  await fill(box('Comment on line 42 (old)'), 'Why drop it?');
  await click(radio('Since your review'));
  expect(document.body.textContent).toContain('src/edge/cache.ts, line 42 (old)');
  expect(box('Comment on line 42 (old)')?.value).toBe('Why drop it?');
  expect(asked('draft')).toEqual([]);
});

test('since my review, a new line is taken only when all the changes show it too', async () => {
  const { asked } = await nextRound();
  await click(labelled('Comment on line 7'));
  await fill(box('Comment on line 7'), 'Why one?');
  expect(document.body.textContent).toContain(
    'GitHub takes comments only on what All changes shows, and it does not show this line.',
  );
  await save('Comment on line 7');
  expect(asked('draft')).toEqual([]);
  expect(box('Comment on line 7')?.value).toBe('Why one?');

  await click(labelled('Comment on line 42'));
  await fill(box('Comment on line 42'), 'And the height?');
  await save('Comment on line 42');
  expect(asked('draft')).toHaveLength(1);
  expect(asked('draft')[0]).toEqual(expect.arrayContaining(['--line=42', '--side=new']));
});

test('after a push a comment waits until I say its line is still the one', async () => {
  let headSha = 'a1';
  const answers = { 'prs draft': () => envelope({ ...DRAFT, receipt: null }) };
  await showPr(() => prDetail({ headSha }), answers);
  await click(labelled('Comment on line 42'));
  await fill(box('Comment on line 42'), 'And the height?');
  headSha = 'b2';
  const { asked } = await showPr(() => prDetail({ headSha }), answers);
  expect(document.body.textContent).toContain('The branch changed since you began this');
  await save('Comment on line 42');
  expect(asked('draft')).toEqual([]);
  await click(button('Keep it here'));
  expect(box('Comment on line 42')?.value).toBe('And the height?');
  await save('Comment on line 42');
  expect(asked('draft')).toHaveLength(1);
});

test('a comment being saved is not sent twice when its field is drawn elsewhere, and says why it failed', async () => {
  const reply = deferred();
  const { asked } = await showPr(() => prDetail({ reviewed: { commit: 'a1', moved: true } }), {
    'prs diff': sinceDiff(SINCE_ROWS),
    'prs draft': () => reply.promise,
  });
  await click(labelled('Comment on line 42'));
  await fill(box('Comment on line 42'), 'And the height?');
  await save('Comment on line 42');
  await click(radio('All changes'));
  expect(box('Comment on line 42')?.readOnly).toBe(true);
  await save('Comment on line 42');
  expect(asked('draft')).toHaveLength(1);
  await act(async () => reply.resolve(failure('GitHub did not answer', 'internal')));
  expect(document.body.textContent).toContain('GitHub did not answer');
  expect(box('Comment on line 42')?.value).toBe('And the height?');
});

test('what waits on the provider counts my drafts, and says findings apart', async () => {
  const finding = { session: 'rev00001', score: 8, at: '2026-12-25T00:00:00Z' };
  const { byTestId } = await showPr(() =>
    prDetail({ drafts: [{ ...DRAFT, finding }], verdict: 'approved' }),
  );
  const status = byTestId('pr-status')[0]?.textContent;
  expect(status).not.toContain('draft comment');
  expect(status).toContain('1 finding from the agent is not decided yet. Only you can see it.');
  // Its author pushed since, which does not hide what I said.
  expect(status).toContain('You approved it. lee-park pushed 3 commits');
});
