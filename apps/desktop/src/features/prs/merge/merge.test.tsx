// @vitest-environment happy-dom
import type { PrDetail, PrMergeRules } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { button, click, envelope, failure, prDetail } from '@/lib/testing';
import { showPr } from '@/lib/testing/showPr';

beforeEach(() => {
  localStorage.clear();
  document.body.innerHTML = '';
});

const HEAD = prDetail().headSha;
const at = (testId: string) =>
  document.querySelector<HTMLElement>(`[data-testid="${testId}"]`) ?? undefined;
const dialog = () => at('merge-pr-dialog')?.textContent;
const merged = () => envelope({ receipt: null });
/** The rules of a pull request, `over` those of one that can be merged each way. */
const rules = (over: Partial<PrMergeRules>) => ({
  merge: { ...(prDetail().merge as PrMergeRules), ...over },
});
const onBitbucket = (over: Partial<PrMergeRules> = {}) => ({
  provider: 'bitbucket' as const,
  ...rules({ methods: ['squash', 'merge', 'fast-forward'], method: 'merge', auto: false, ...over }),
});

test("Merge confirms with the checks and the repository's way, then merges what was shown", async () => {
  let state: PrDetail['state'] = 'open';
  const { byTestId, asked } = await showPr(() => prDetail({ state }), {
    'prs merge': () => {
      state = 'merged';
      return merged();
    },
  });
  await click(at('merge-pr'));
  expect(dialog()).toContain('the default of storefront on GitHub.');
  await click(button('Not yet'));
  expect(asked('merge')).toEqual([]);

  await click(at('merge-pr'));
  await click(at('confirm-merge-pr'));
  expect(asked('merge')).toEqual([
    ['--caller', 'app', '--squash', `--head=${HEAD}`, '--', 'storefront', '477'],
  ]);
  // Read again, the merged PR offers no Merge.
  expect(asked('show')).toHaveLength(2);
  expect(byTestId('merge-pr')).toHaveLength(0);
});

test('with failing checks the confirm is Merge anyway, which passes --yes', async () => {
  const { asked } = await showPr(() => prDetail({ checks: 'failing' }), { 'prs merge': merged });
  await click(at('merge-pr'));
  expect(dialog()).toContain('Its checks are failing.');
  await click(button('Merge anyway'));
  expect(asked('merge')[0]).toContain('--yes');
});

test('Merge when checks pass turns on auto-merge, then the PR offers Cancel auto-merge', async () => {
  let autoMerge: PrDetail['autoMerge'] = null;
  const { byTestId, asked } = await showPr(() => prDetail({ checks: 'pending', autoMerge }), {
    'prs merge': (args) => {
      autoMerge = args.includes('--auto') ? 'rebase' : null;
      return merged();
    },
  });
  await click(at('merge-method'));
  await click(at('merge-method-rebase'));
  await click(at('merge-method'));
  await click(at('merge-when-ready'));
  await click(button('Merge when checks pass'));
  expect(dialog()).toContain('GitHub merges it once its required checks and reviews pass.');
  await click(at('confirm-merge-pr'));
  expect(asked('merge')).toEqual([
    ['--caller', 'app', '--auto', '--rebase', `--head=${HEAD}`, '--', 'storefront', '477'],
  ]);
  // Read again, auto-merge is on: no Merge, but the method and Cancel auto-merge.
  expect(byTestId('merge-pr')).toHaveLength(0);
  expect(byTestId('auto-merge-on')[0]?.textContent).toContain('Rebase and merge');
  await click(button('Cancel auto-merge'));
  expect(asked('merge')[1]).toEqual([
    '--caller',
    'app',
    '--disable-auto',
    '--',
    'storefront',
    '477',
  ]);
  expect(byTestId('auto-merge-on')).toHaveLength(0);
  expect(byTestId('merge-pr')).toHaveLength(1);
});

test("on Bitbucket it goes in the target branch's way, and only the allowed ones are offered", async () => {
  const { byTestId, asked } = await showPr(() => prDetail(onBitbucket()), { 'prs merge': merged });
  await click(at('merge-method'));
  expect(byTestId('merge-method-fast-forward')).toHaveLength(1);
  expect(byTestId('merge-method-rebase')).toHaveLength(0);
  expect(byTestId('merge-when-ready')).toHaveLength(0);
  await click(at('merge-method-merge'));
  await click(at('merge-pr'));
  expect(dialog()).toContain(
    'It goes in as a merge commit, the default of storefront on Bitbucket.',
  );
  await click(at('confirm-merge-pr'));
  expect(asked('merge')[0]?.slice(0, 3)).toEqual(['--caller', 'app', '--merge']);
});

test('one allowed way and no auto-merge is a plain button', async () => {
  const { byTestId } = await showPr(() =>
    prDetail(rules({ methods: ['rebase'], method: 'rebase', auto: false })),
  );
  expect(byTestId('merge-pr')).toHaveLength(1);
  expect(byTestId('merge-method')).toHaveLength(0);
});

test('a default Mesa cannot do leads to Bitbucket, and another way can still be picked', async () => {
  const pr = onBitbucket({ method: null, elsewhere: 'squash, fast forward' });
  const { byTestId, asked } = await showPr(() => prDetail(pr), { 'prs merge': merged });
  await click(at('merge-pr'));
  expect(dialog()).toContain('"squash, fast forward" by default, which Mesa cannot do');
  expect(dialog()).toContain('Open it on Bitbucket');
  expect(byTestId('confirm-merge-pr')).toHaveLength(0);
  await click(at('close-merge-pr'));
  await click(at('merge-method'));
  await click(at('merge-method-squash'));
  await click(at('merge-pr'));
  await click(at('confirm-merge-pr'));
  expect(asked('merge')[0]).toContain('--squash');
});

test('what blocks it is said before it is confirmed, on either provider', async () => {
  const blocked = ['It needs 2 approvals and has 1.'];
  for (const pr of [rules({ blocked }), onBitbucket({ blocked })]) {
    document.body.innerHTML = '';
    const { byTestId, asked } = await showPr(() => prDetail({ ...pr, conflict: true }), {
      'prs merge': merged,
    });
    await click(at('merge-pr'));
    expect(byTestId('merge-held')[0]?.textContent).toContain('It conflicts with main.');
    expect(byTestId('merge-held')[0]?.textContent).toContain(blocked[0]);
    await click(button('Try anyway'));
    expect(asked('merge')[0]).toContain('--yes');
  }
});

test('who may not merge sees no Merge; when that did not read, the provider decides', async () => {
  const { byTestId } = await showPr(() => prDetail({ mayMerge: false }));
  expect(byTestId('merge-pr')).toHaveLength(0);
  document.body.innerHTML = '';
  await showPr(() => prDetail({ state: 'closed', merge: null }));
  expect(at('merge-pr')).toBeUndefined();
  document.body.innerHTML = '';
  const unread = { methods: null, method: null, auto: false, blocked: null };
  const { asked } = await showPr(() => prDetail({ mayMerge: null, ...rules(unread) }), {
    'prs merge': merged,
  });
  await click(at('merge-pr'));
  await click(at('confirm-merge-pr'));
  expect(asked('merge')).toEqual([
    ['--caller', 'app', `--head=${HEAD}`, '--', 'storefront', '477'],
  ]);
  // Each way there is on GitHub is still there to pick.
  await click(at('merge-method'));
  await click(at('merge-method-merge'));
  await click(at('merge-pr'));
  await click(at('confirm-merge-pr'));
  expect(asked('merge')[1]).toContain('--merge');
});

test('a merge refused as the branch moved reads the pull request again', async () => {
  const { asked } = await showPr(prDetail, {
    'prs merge': () => failure('it has new commits, so it was not merged', 'usage'),
  });
  await click(at('merge-pr'));
  await click(at('confirm-merge-pr'));
  expect(asked('show')).toHaveLength(2);
});
