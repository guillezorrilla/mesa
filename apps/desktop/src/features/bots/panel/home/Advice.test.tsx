// @vitest-environment happy-dom
import type { Advice } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, fill, managedRow, testBot } from '@/lib/testing';
import { button, group, home, named, scout, showPanel, worker } from '../panelTesting';

beforeEach(() => localStorage.clear());

const advisor = testBot('scout', { advisorLines: 400 });
const entry = (id: string, extra: Partial<Advice>): Advice => ({
  id,
  advisor: 'scout',
  kind: 'question',
  project: 'lantern-cove',
  state: 'needs-you',
  author: { session: 'eeeeeeee', agent: 'claude' },
  at: '2026-12-15T09:00:00.000Z',
  ...extra,
});
const asker = managedRow('eeeeeeee', { goal: 'Chart the tide' });
const show = (log: Advice[]) =>
  showPanel(
    { bot: advisor, sessions: [home, worker, asker] },
    {
      'advisor log': () => envelope(log),
      'advisor answer': () => envelope(log[0]),
      'advisor correct': () => envelope(log[0]),
    },
  );

test('a question the advisor left to the person is a card, answered by its recommendation', async () => {
  const { asked } = await show([
    entry('a1', {
      text: 'Metres or feet?',
      options: ['metres', 'feet'],
      recommendation: 'metres',
      reason: 'The charts say nothing',
    }),
  ]);
  const card = named('Chart the tide asks');
  expect(card?.textContent).toContain('Metres or feet?');
  await click(button('Details', card));
  expect(card?.textContent).toContain('The charts say nothing');
  await click(button('metres', card));
  expect(asked('advisor answer')).toEqual([['advisor', 'answer', '--', 'a1', 'metres']]);
});

test('a plan gets the go, or what to change; a pull request is done with', async () => {
  const { asked } = await show([
    entry('a2', { kind: 'plan', text: 'Round the heights', recommendation: 'Keep them exact' }),
    entry('a3', { kind: 'pull-request', pr: 7, title: 'Tide clock', url: 'https://x.test/7' }),
    // Reviewed again since: the last review is the one that waits.
    entry('a0', { kind: 'pull-request', pr: 7, title: 'Tide clock', url: 'https://x.test/7' }),
  ]);
  expect(group('Needs you')?.querySelectorAll('[data-testid="need-card"]')).toHaveLength(2);
  expect(group('Decided')?.textContent).toContain('Replaced');
  expect(group('Decided')?.textContent).not.toContain('You decided');
  const plan = named('Chart the tide has a plan');
  // Read before Go, not behind a button.
  expect(plan?.textContent).toContain('Keep them exact');
  await click(button('Go', plan));
  await click(button('Say what to change', plan));
  await fill(plan?.querySelector('input') as HTMLInputElement, 'Keep one decimal');
  await click(button('Send', plan));
  await click(button('Done', named('Chart the tide has a pull request')));
  expect(asked('advisor answer')).toEqual([
    ['advisor', 'answer', '--', 'a2', 'go'],
    ['advisor', 'answer', '--because=Keep one decimal', '--', 'a2', 'change'],
    ['advisor', 'answer', '--', 'a3'],
  ]);
});

test('what it decided is listed with the reason and can be corrected, but not what the person said', async () => {
  const { asked, byTestId } = await show([
    entry('a6', { state: 'waiting', text: 'Which harbour?' }),
    entry('a5', {
      state: 'answered',
      text: 'Metres or feet?',
      answer: 'metres',
      reason: 'AGENTS.md says SI units',
    }),
    entry('a4', { state: 'answered', text: 'Which tide?', answer: 'ebb', person: '2026-12-15' }),
  ]);
  expect(group('Waiting for its answer')?.textContent).toContain('Which harbour?');
  expect(group('Decided')?.textContent).toContain('You decided');
  const [, its, yours] = byTestId('advice-row');
  await click(yours?.querySelector('button') ?? undefined);
  expect(button('Correct', yours)).toBeUndefined();
  await click(its?.querySelector('button') ?? undefined);
  expect(its?.textContent).toContain('AGENTS.md says SI units');
  await click(button('Correct', its));
  await fill(its?.querySelector('input') as HTMLInputElement, 'Feet');
  await click(button('Send', its));
  expect(asked('advisor correct')).toEqual([['advisor', 'correct', '--', 'a5', 'Feet']]);
});

test('a bot that was asked nothing has neither list', async () => {
  await showPanel({ bot: scout });
  expect(group('Decided')).toBeNull();
  expect(group('Waiting for its answer')).toBeNull();
});
