// @vitest-environment happy-dom
import type { CheckedRun, PrChecks, PrDetail } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { button, click, envelope, failure, labelled, prDetail, tab } from '@/lib/testing';
import { showPr, side } from '@/lib/testing/showPr';

beforeEach(() => localStorage.clear());

const run = (name: string, state: CheckedRun['state'], over: Partial<CheckedRun> = {}) => ({
  name,
  state,
  ...over,
});
/** What each provider's checks are, with one that fails. */
const CHECKS = {
  github: [
    run('coverage', 'failing', { url: 'https://example.test/coverage' }),
    run('unit tests', 'failing', { log: '901', url: 'https://example.test/901' }),
    run('end to end', 'pending'),
    run('lint', 'passing', { log: '902' }),
  ],
  bitbucket: [
    run('Pipeline #8', 'failing', {
      url: 'https://example.test/8',
      steps: [run('Build', 'passing', { log: '8/a' }), run('Test', 'failing', { log: '8/b' })],
    }),
    run('Pipeline #7', 'passing'),
  ],
};
const pr = (over: Partial<PrDetail> = {}) =>
  prDetail({ checks: 'failing', checkList: [run('unit tests', 'failing')], ...over });
const read = (provider: 'github' | 'bitbucket', over: Partial<PrChecks> = {}) =>
  envelope({
    project: 'storefront',
    provider,
    pr: null,
    state: 'failing',
    checks: CHECKS[provider],
    comments: [],
    ...over,
  });
const log = () => envelope({ lines: ['expected 3', 'received 4'], total: 2 });

test.each([
  ['github', '901', 'GitHub Actions', '1 passed'],
  ['bitbucket', '8/b', 'Bitbucket Pipelines', '1 passed'],
] as const)(
  'the words in the head open the checks on %s, with the log of what fails and no agent to ask',
  async (provider, id, runs, passed) => {
    const { asked } = await showPr(() => pr({ provider }), {
      'prs checks': () => read(provider),
      'prs log': log,
    });
    expect(tab('Checks')?.querySelector('svg')?.getAttribute('aria-label')).toBe('1 check failing');
    await click(button('1 check failing'));
    // One with no log of its own does not keep the log of the next from showing.
    expect(tab('Checks')?.getAttribute('aria-selected')).toBe('true');
    expect(asked('checks')).toEqual([['--', 'storefront', '477']]);
    expect(asked('log')).toHaveLength(1);
    expect(asked('log')[0]).toContain(id);
    for (const words of [runs, passed, 'received 4']) expect(side()).toContain(words);
    expect(button('Ask the agent to fix it')).toBeUndefined();
    expect(
      document.querySelector('[role="tabpanel"] a[href^="https://example.test/"]'),
    ).not.toBeNull();
    await click(labelled('Refresh'));
    expect(asked('checks')).toHaveLength(2);
  },
);

test('a log that is no longer kept says so with the way to its page, and in no other words', async () => {
  const url = 'https://bitbucket.org/kelp/storefront/pipelines/results/8/steps/b';
  await showPr(
    () => pr({ provider: 'bitbucket' }),
    {
      'prs checks': () => read('bitbucket'),
      'prs log': () =>
        failure(`Bitbucket no longer keeps this log. Its page: ${url}`, 'not_found', {
          reason: 'log-gone',
          url,
        }),
    },
    { at: 'checks' },
  );
  expect(side()).toContain('This log is no longer kept. Open its page');
  expect(side()).not.toContain(url);
  expect(document.querySelector(`[role="tabpanel"] a[href="${url}"]`)?.textContent).toBe(
    'Open its page',
  );
});

test('checks that ended since are read with the pull request once, so its head says the same', async () => {
  let checks: PrDetail['checks'] = 'pending';
  const { asked } = await showPr(
    () => pr({ checks, checkList: [run('unit tests', 'pending')] }),
    {
      'prs checks': () => {
        checks = 'passing';
        return read('github', { state: 'passing', checks: [run('unit tests', 'passing')] });
      },
    },
    { at: 'checks' },
  );
  expect(asked('show')).toHaveLength(2);
  expect(button('Checks pass')).toBeDefined();
});

test('checks that cannot be read say so over those that came with the pull request', async () => {
  await showPr(pr, { 'prs checks': () => failure('gh timed out', 'internal') }, { at: 'checks' });
  expect(side()).toContain('gh timed out');
  expect(side()).toContain('unit tests');
});
