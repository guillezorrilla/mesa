// @vitest-environment happy-dom
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import {
  button,
  click,
  deferred,
  envelope,
  failure,
  fill,
  labelled,
  PR_DRAFTS,
  prDetail,
  press,
  radio,
} from '@/lib/testing';
import { box, card, inside, showPr } from '@/lib/testing/showPr';

beforeEach(() => localStorage.clear());

const agent = 'claude';
const answered = (answer: string, head = prDetail().headSha) =>
  envelope({ agent: 'claude', answer, head });
const ask = async (line: string, words: string) => {
  await click(labelled(`Comment on ${line}`));
  await click(radio('Ask Claude'));
  await fill(box(`Ask about ${line}`), words);
  await press(box(`Ask about ${line}`), 'Enter', { metaKey: true });
};

test('an answer sits on its line for me alone, becomes a comment, and closes', async () => {
  const { asked } = await showPr(
    prDetail,
    { 'prs ask': () => answered('It is **per size**.') },
    { agent },
  );
  await ask('line 42', 'Why the width?');
  expect(asked('ask')).toEqual([
    [
      '--text=Why the width?',
      '--path=src/edge/cache.ts',
      '--line=42',
      '--side=new',
      expect.stringMatching(/^--id=[\w-]+$/),
      '--',
      'storefront',
      '477',
    ],
  ]);
  const answer = () => card('Answer, cache.ts:42');
  expect(answer()?.textContent).toContain('Only you see it');
  expect(answer()?.textContent).toContain('Why the width?');
  expect(answer()?.querySelector('strong')?.textContent).toBe('per size');
  expect(box('Ask about line 42')).toBeNull();
  await click(inside(answer(), 'Use as my comment'));
  expect(answer()).toBeNull();
  expect(box('Comment on line 42')?.value).toBe('It is **per size**.');
  expect(asked('draft')).toEqual([]);

  await ask('line 41', 'And this?');
  await click(inside(card('Answer, cache.ts:41'), 'Close'));
  expect(card('Answer, cache.ts:41')).toBeNull();
});

test('a follow-up goes to the agent I chose, with the turns before it, and joins its answer', async () => {
  const read: (string | undefined)[] = [];
  const { asked } = await showPr(
    prDetail,
    {
      'prs ask': (args, stdin) => {
        read.push(stdin);
        return args.includes('--follow-up')
          ? envelope({ agent: 'codex', answer: 'Yes.', head: prDetail().headSha })
          : answered('Per size.');
      },
    },
    { agent },
  );
  await ask('line 42', 'Why the width?');
  const answer = () => card('Answer, cache.ts:42');
  await click(inside(answer(), 'Ask a follow-up'));
  await click(labelled('Choose who to ask'));
  const items = [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')];
  expect(items.map((item) => item.textContent)).toEqual([
    'Project defaultClaude Code',
    'Claude Code',
    'Codex',
    'Antigravity CLI',
  ]);
  await click(items[2]);
  await fill(box('Your follow-up'), 'Always?');
  await press(box('Your follow-up'), 'Enter', { metaKey: true });
  expect(asked('ask')[1]).toEqual([
    '--text=Always?',
    '--path=src/edge/cache.ts',
    '--line=42',
    '--side=new',
    '--agent=codex',
    '--follow-up',
    expect.stringMatching(/^--id=/),
    '--',
    'storefront',
    '477',
  ]);
  expect(read).toEqual([
    undefined,
    JSON.stringify([{ question: 'Why the width?', answer: 'Per size.' }]),
  ]);
  for (const words of ['Codex answered', 'Why the width?', 'Per size.', 'Always?', 'Yes.'])
    expect(answer()?.textContent).toContain(words);
  expect(box('Your follow-up')).toBeNull();
});

test('an ask that fails says so and keeps the question', async () => {
  await showPr(
    prDetail,
    { 'prs ask': () => failure('Claude Code did not answer within 120 seconds', 'internal') },
    { agent },
  );
  await ask('line 42', 'Why the width?');
  expect(document.body.textContent).toContain('did not answer within 120 seconds');
  expect(box('Ask about line 42')?.value).toBe('Why the width?');
  // The same words as a comment, with nothing said of the ask.
  await click(radio('Comment'));
  expect(box('Comment on line 42')?.value).toBe('Why the width?');
  expect(document.body.textContent).not.toContain('did not answer within 120 seconds');
});

test('Cancel ends an ask that runs, and its question stays in the field', async () => {
  const reply = deferred();
  const { asked } = await showPr(
    prDetail,
    {
      'prs ask': (args) =>
        args[3]?.startsWith('--cancel=') ? envelope({ cancelled: true }) : reply.promise,
    },
    { agent },
  );
  await ask('line 42', 'Why the width?');
  const id = asked('ask')[0]?.find((arg) => arg.startsWith('--id=')) ?? '';
  expect(document.body.textContent).toContain('Claude is reading the code');
  await click(button('Cancel'));
  expect(asked('ask')[1]).toEqual([id.replace('--id', '--cancel'), '--', 'storefront', '477']);
  // How the question itself ends, once its agent has.
  await act(async () => reply.resolve(failure('the question was cancelled', 'usage')));
  expect(box('Ask about line 42')?.value).toBe('Why the width?');
  expect(box('Ask about line 42')?.readOnly).toBe(false);
  expect(document.body.textContent).not.toContain('the question was cancelled');
  await click(button('Cancel'));
  expect(box('Ask about line 42')).toBeNull();
});

test('Esc puts a question, and an answer made a comment, away for their line to bring back', async () => {
  await showPr(prDetail, { 'prs ask': () => answered('Per size.') }, { agent });
  await click(labelled('Comment on line 42'));
  await click(radio('Ask Claude'));
  await fill(box('Ask about line 42'), 'Why the width?');
  await press(box('Ask about line 42'), 'Escape');
  expect(box('Ask about line 42')).toBeNull();
  await click(labelled('Comment on line 42'));
  expect(box('Ask about line 42')?.value).toBe('Why the width?');
  await press(box('Ask about line 42'), 'Enter', { metaKey: true });
  await click(inside(card('Answer, cache.ts:42'), 'Use as my comment'));
  await fill(box('Comment on line 42'), 'One per size?');
  await press(box('Comment on line 42'), 'Escape');
  await click(labelled('Comment on line 42'));
  expect(box('Comment on line 42')?.value).toBe('One per size?');
});

test('an answer about a newer head than the one shown is not put on its line', async () => {
  let headSha = 'a1';
  await showPr(
    () => prDetail({ headSha }),
    {
      'prs ask': () => {
        headSha = 'b7';
        return answered('Per size.', headSha);
      },
    },
    { agent },
  );
  await ask('line 42', 'Why the width?');
  expect(card('Answer, cache.ts:42')).toBeNull();
  expect(box('Ask about line 42')?.value).toBe('Why the width?');
  expect(document.body.textContent).toContain('line 42 may be other code now');
});

test('Finish review has its words written from my drafts, after mine, and sends nothing', async () => {
  const reply = deferred();
  let first = true;
  const { asked, byTestId } = await showPr(
    () => prDetail({ drafts: PR_DRAFTS }),
    {
      'prs ask': () => {
        if (!first) return reply.promise;
        first = false;
        return failure('Claude Code gave no answer', 'internal');
      },
    },
    { agent, at: 'finish' },
  );
  const write = () => inside(byTestId('finish-review-dialog')[0], 'Write it from my comments');
  await fill(box('Your words'), 'Nice.');
  await click(write());
  expect(byTestId('finish-review-dialog')[0]?.textContent).toContain('Claude Code gave no answer');
  expect(box('Your words')?.value).toBe('Nice.');
  await click(write());
  expect(box('Your words')?.readOnly).toBe(true);
  await act(async () => reply.resolve(answered('Two things on the key.')));
  expect(box('Your words')?.value).toBe('Nice.\n\nTwo things on the key.');
  expect(asked('ask')[0]).toEqual([
    '--summary',
    expect.stringMatching(/^--id=/),
    '--',
    'storefront',
    '477',
  ]);
  expect(asked('finish')).toEqual([]);
  await fill(box('Your words'), 'Two things.');
  expect(box('Your words')?.value).toBe('Two things.');
});

test('the words being written for me can be cancelled, and mine stay', async () => {
  const reply = deferred();
  const { asked, byTestId } = await showPr(
    () => prDetail({ drafts: PR_DRAFTS }),
    {
      'prs ask': (args) =>
        args.some((arg) => arg.startsWith('--cancel='))
          ? envelope({ cancelled: true })
          : reply.promise,
    },
    { agent, at: 'finish' },
  );
  const dialog = () => byTestId('finish-review-dialog')[0];
  await fill(box('Your words'), 'Nice.');
  await click(inside(dialog(), 'Write it from my comments'));
  const id = asked('ask')[0]?.find((arg) => arg.startsWith('--id=')) ?? '';
  await click(inside(dialog(), 'Cancel'));
  expect(asked('ask')[1]).toEqual([id.replace('--id', '--cancel'), '--', 'storefront', '477']);
  // Its answer came all the same.
  await act(async () => reply.resolve(answered('Two things.')));
  expect(box('Your words')?.value).toBe('Nice.');
  expect(box('Your words')?.readOnly).toBe(false);
  expect(inside(dialog(), 'Write it from my comments')).toBeDefined();
});
