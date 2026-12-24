// @vitest-environment happy-dom
import type { CheckedRun, PrChecks, PrComment } from '@mesa/core';
import { beforeEach, expect, test, vi } from 'vitest';
import { button, click, envelope, failure, fakeBridge, renderWithMesa } from '@/lib/testing';
import { type SessionFiles, SessionFilesContext } from '../files/sessionFiles';
import { ChecksColumn } from './ChecksColumn';

// Invented pull requests: the storefront's on GitHub, atlas-api's on Bitbucket.

const run = (name: string, state: CheckedRun['state'], over: Partial<CheckedRun> = {}) => ({
  name,
  state,
  ...over,
});
const comment = (id: string, over: Partial<PrComment> = {}): PrComment => ({
  id,
  author: 'lee',
  bot: false,
  path: null,
  line: null,
  body: `Words of ${id}`,
  at: '2026-12-24T10:00:00Z',
  resolved: false,
  replies: [],
  ...over,
});
const checks = (over: Partial<PrChecks> = {}): PrChecks => ({
  project: 'storefront',
  provider: 'github',
  pr: {
    number: 47,
    title: 'Cache menu images at the edge',
    url: 'https://example.test/storefront/pull/47',
    state: 'open',
    branch: 'feat/cache',
    base: 'main',
  },
  state: 'failing',
  checks: [
    run('unit tests', 'failing', { seconds: 41, log: '901', url: 'https://example.test/901' }),
    run('end to end', 'pending'),
    run('lint', 'passing', { seconds: 12, log: '902' }),
  ],
  comments: [
    comment('c1', { path: 'src/menu.ts', line: 14 }),
    comment('c2', { author: 'reef-bot', bot: true }),
    comment('c3', { resolved: true }),
  ],
  ...over,
});

const open = vi.fn();
const show = async (answers: Parameters<typeof fakeBridge>[0]) => {
  const fake = fakeBridge({ 'prs setup': () => envelope([]), ...answers });
  await renderWithMesa(
    <SessionFilesContext value={{ open } as unknown as SessionFiles}>
      <ChecksColumn session="aaaaaaaa" project="storefront" branch="feat/cache" />
    </SessionFilesContext>,
    fake.bridge,
  );
  return fake.calls;
};
const text = () => document.body.textContent ?? '';
const rows = () =>
  [...document.querySelectorAll<HTMLElement>('[data-check]')].map((row) => row.dataset.check);
const cards = () =>
  [...document.querySelectorAll<HTMLElement>('[data-comment]')].map((card) => card.dataset.comment);
const fold = (name: string) =>
  [...document.querySelectorAll('button')].find((b) => b.textContent?.includes(name));

beforeEach(() => open.mockClear());

test('what fails and runs shows first, the passed ones fold, and a failing log goes to the agent', async () => {
  const calls = await show({
    'prs checks': () => envelope(checks()),
    'prs log': () => envelope({ lines: ['expected 3', 'received 4'], total: 2 }),
    'prs send': () => envelope({ id: 'r1', target: 'aaaaaaaa', status: 'delivered' }),
  });
  expect(text()).toContain('#47');
  expect(text()).toContain('GitHub Actions');
  expect(rows()).toEqual(['unit tests', 'end to end']);
  await click(fold('1 passed'));
  expect(rows()).toEqual(['unit tests', 'end to end', 'lint']);

  await click(fold('unit tests'));
  expect(text()).toContain('received 4');
  await click(button('Ask the agent to fix it'));
  expect(calls.at(-1)?.join(' ')).toContain('prs send --no-from --log=901 -- aaaaaaaa 47');
  expect(text()).toContain('The agent has it');
});

test('comments part by who wrote them, open their file, and Queue sends one', async () => {
  const calls = await show({
    'prs checks': () => envelope(checks()),
    'prs send': () => envelope({ id: 'r1', target: 'aaaaaaaa', status: 'delivered' }),
  });
  expect(cards()).toEqual(['c1', 'c2']);
  await click(fold('src/menu.ts'));
  expect(open).toHaveBeenCalledWith('aaaaaaaa', { path: 'src/menu.ts', line: 14 });
  await click(button('Queue'));
  expect(calls.at(-1)?.join(' ')).toContain('prs send --no-from --comment=c1 -- aaaaaaaa 47');
  expect(document.querySelector('[data-comment="c1"]')?.textContent).toContain('Queued');
  await click(button('Bots'));
  expect(cards()).toEqual(['c2']);
  await click(button('Humans'));
  expect(cards()).toEqual(['c1']);
});

test('a comment that could not be sent says so and can be sent again', async () => {
  await show({
    'prs checks': () => envelope(checks()),
    'prs send': () => failure('The session has ended.', 'not_live'),
  });
  await click(button('Queue'));
  expect(text()).toContain('The session has ended.');
  expect(document.querySelector('[data-comment="c1"]')?.textContent).not.toContain('Queued');
});

test('a failing Bitbucket pipeline opens on its steps, each with its own log', async () => {
  const calls = await show({
    'prs checks': () =>
      envelope(
        checks({
          provider: 'bitbucket',
          checks: [
            run('Pipeline #8', 'failing', {
              steps: [
                run('Build', 'passing', { log: '8/{a}' }),
                run('Test', 'failing', { log: '8/{b}' }),
              ],
            }),
          ],
        }),
      ),
    'prs log': () => envelope({ lines: ['tide test failed'], total: 1 }),
  });
  expect(text()).toContain('Bitbucket Pipelines');
  expect(rows()).toEqual(['Pipeline #8', 'Build', 'Test']);
  await click(fold('Test'));
  expect(calls.at(-1)?.join(' ')).toContain('prs log -- storefront 8/{b}');
  expect(text()).toContain('tide test failed');
});

test('a branch with no pull request says so', async () => {
  await show({
    'prs checks': () => envelope(checks({ pr: null, state: null, checks: [], comments: [] })),
  });
  expect(text()).toContain('No pull request yet');
});
