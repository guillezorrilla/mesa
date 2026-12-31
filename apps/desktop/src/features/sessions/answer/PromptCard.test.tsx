// @vitest-environment happy-dom
import type { PendingPrompt } from '@mesa/core';
import { expect, test } from 'vitest';
import {
  asking,
  busy,
  click,
  envelope,
  failure,
  fakeBridge,
  fill,
  press,
  renderWithMesa,
  toastTexts,
} from '@/lib/testing';
import { PromptCard } from './PromptCard';

const permission: PendingPrompt = {
  status: 'pending',
  session: 'aaaaaaaa',
  id: 'p1',
  kind: 'permission',
  tool: 'Bash',
  summary: 'touch beacon.txt',
  options: [
    { id: 'allow', label: 'Allow' },
    { id: 'deny', label: 'Deny' },
  ],
  freeText: false,
};
const question: PendingPrompt = {
  ...permission,
  id: 'q1',
  kind: 'question',
  tool: 'AskUserQuestion',
  summary: 'Tea or coffee?',
  options: [
    { id: '1', label: 'Tea' },
    { id: '2', label: 'Coffee' },
  ],
  freeText: true,
};
const button = (label: string) =>
  [...document.querySelectorAll<HTMLButtonElement>('button')].find(
    (b) => (b.getAttribute('aria-label') ?? b.textContent) === label,
  );

test('a waiting session shows its prompt with options as buttons; Allow answers it and the card closes', async () => {
  const { bridge, calls } = fakeBridge({
    prompt: () => envelope(permission),
    answer: () => envelope({ answered: true, prompt: 'p1', option: 'allow', receipt: null }),
  });
  const byTestId = await renderWithMesa(<PromptCard row={asking} />, bridge);
  const card = byTestId('session-prompt')[0];
  expect(card?.textContent).toContain('Allow Bash?');
  expect(card?.textContent).toContain('touch beacon.txt');
  expect(button('Deny')).toBeDefined();
  await click(button('Allow'));
  expect(calls).toContainEqual([
    '--json',
    'answer',
    '--via',
    'app',
    '--prompt',
    'p1',
    '--',
    'aaaaaaaa',
    'allow',
  ]);
  expect(byTestId('session-prompt')).toHaveLength(0);
});

test('the card takes the keys, so Enter meant for the composer answers nothing; a number key selects, Enter gives it; a digit in the field is text', async () => {
  const { bridge, calls } = fakeBridge({
    prompt: () => envelope(question),
    answer: () => envelope({ answered: true, prompt: 'q1', receipt: null }),
  });
  const byTestId = await renderWithMesa(<PromptCard row={asking} />, bridge);
  const card = byTestId('session-prompt')[0];
  expect(document.activeElement).toBe(card);
  await press(card, 'Enter');
  const input = document.querySelector<HTMLInputElement>('[aria-label="Or type an answer"]');
  await press(input ?? undefined, '2');
  expect(calls.filter((c) => c[1] === 'answer')).toEqual([]);
  await press(card, '2');
  expect(document.activeElement?.getAttribute('aria-label')).toBe('Coffee');
  expect(calls.filter((c) => c[1] === 'answer')).toEqual([]);
  await click(button('Coffee'));
  expect(
    calls
      .filter((c) => c[1] === 'answer')
      .at(-1)
      ?.at(-1),
  ).toBe('2');
  expect(byTestId('session-prompt')).toHaveLength(0);
});

test('a question takes a typed answer too', async () => {
  const { bridge, calls } = fakeBridge({
    prompt: () => envelope(question),
    answer: () => envelope({ answered: true, prompt: 'q1', receipt: null }),
  });
  const byTestId = await renderWithMesa(<PromptCard row={asking} />, bridge);
  expect(byTestId('session-prompt')[0]?.textContent).toContain('Tea or coffee?');
  const input = document.querySelector<HTMLInputElement>('[aria-label="Or type an answer"]');
  await fill(input, 'matcha');
  await click(input?.form?.querySelector<HTMLButtonElement>('button[type="submit"]') ?? undefined);
  expect(calls).toContainEqual([
    '--json',
    'answer',
    '--via',
    'app',
    '--prompt',
    'q1',
    '--text',
    'matcha',
    '--',
    'aaaaaaaa',
  ]);
});

test('several questions show one at a time and go together at the end', async () => {
  const several: PendingPrompt = {
    ...question,
    options: [],
    freeText: false,
    questions: [
      { question: 'Tea or coffee?', multi: false, options: question.options },
      {
        question: 'What goes with it?',
        multi: true,
        options: [
          { id: '1', label: 'Milk' },
          { id: '2', label: 'Honey' },
          { id: '3', label: 'Lemon' },
        ],
      },
    ],
  };
  const { bridge, calls } = fakeBridge({
    prompt: () => envelope(several),
    answer: () => envelope({ answered: true, prompt: 'q1', receipt: null }),
  });
  const byTestId = await renderWithMesa(<PromptCard row={asking} />, bridge);
  const card = byTestId('session-prompt')[0];
  expect(card?.textContent).toContain('1 of 2');
  expect(button('Next')?.disabled).toBe(true);
  await click(button('Coffee'));
  await click(button('Next'));
  expect(card?.textContent).toContain('What goes with it?');
  await click(button('Milk'));
  await click(button('Lemon'));
  await click(button('Back'));
  expect(button('Coffee')?.getAttribute('aria-checked')).toBe('true');
  await click(button('Next'));
  await fill(
    document.querySelector<HTMLInputElement>('[aria-label="Or type your own answer"]'),
    'ginger',
  );
  expect(calls.filter((c) => c[1] === 'answer')).toEqual([]);
  await click(button('Send 2 answers'));
  const sent = calls.find((c) => c[1] === 'answer');
  expect(sent?.slice(0, 7)).toEqual([
    '--json',
    'answer',
    '--via',
    'app',
    '--prompt',
    'q1',
    '--answers',
  ]);
  expect(JSON.parse(sent?.[7] ?? '')).toEqual([{ option: '2' }, { option: '1,3', text: 'ginger' }]);
  expect(byTestId('session-prompt')).toHaveLength(0);
});

test('a stale answer is toasted and the prompt read again; an unqualified one says why', async () => {
  let shown: PendingPrompt = permission;
  const { bridge } = fakeBridge({
    prompt: () => envelope(shown),
    answer: () => {
      shown = { status: 'unsupported', session: 'aaaaaaaa', reason: 'answer it in the pane' };
      return failure('stale answer: session aaaaaaaa now waits on another prompt', 'usage');
    },
  });
  const byTestId = await renderWithMesa(<PromptCard row={asking} />, bridge);
  await click(button('Allow'));
  expect(toastTexts(byTestId)).toContain(
    'stale answer: session aaaaaaaa now waits on another prompt',
  );
  expect(byTestId('session-prompt')[0]?.textContent).toBe('answer it in the pane');
});

test('a session not waiting shows no card and reads nothing', async () => {
  const { bridge, calls } = fakeBridge();
  const byTestId = await renderWithMesa(<PromptCard row={busy} />, bridge);
  expect(byTestId('session-prompt')).toHaveLength(0);
  expect(calls.filter((c) => c[1] === 'prompt')).toEqual([]);
});

test('an edit to allow shows its lines, and says what they leave out', async () => {
  const edit = {
    hunk: [' crew = 0', '-if not crew:', '+if crew is None:'],
    notes: ['Replaces every match in the file.', 'Changed lines not shown: 2.'],
  };
  const { bridge } = fakeBridge({
    prompt: () => envelope({ ...permission, tool: 'Edit', summary: '/w/ships.py', edit }),
  });
  const byTestId = await renderWithMesa(<PromptCard row={asking} />, bridge);
  const card = byTestId('session-prompt')[0];
  expect(card?.textContent).toContain('/w/ships.py');
  const changes = card?.querySelector('[aria-label="Changes"]');
  expect(changes?.textContent).toBe(edit.hunk.join(''));
  expect(card?.textContent).toContain('Replaces every match in the file.');
  expect(card?.textContent).toContain('Changed lines not shown: 2.');
});

test('a plan to start on reads as Markdown in its card', async () => {
  const plan = '## Paint the boat\n\n1. Sand it\n2. Paint it';
  const { bridge } = fakeBridge({
    prompt: () => envelope({ ...permission, tool: 'ExitPlanMode', summary: 'ExitPlanMode', plan }),
  });
  const byTestId = await renderWithMesa(<PromptCard row={asking} />, bridge);
  const card = byTestId('session-prompt')[0];
  expect(card?.textContent).toContain('Start on this plan?');
  expect(card?.querySelector('h2')?.textContent).toBe('Paint the boat');
  expect(card?.querySelectorAll('ol li')).toHaveLength(2);
  expect(card?.textContent).not.toContain('ExitPlanMode');
});
