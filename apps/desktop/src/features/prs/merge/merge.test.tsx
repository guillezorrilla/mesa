// @vitest-environment happy-dom
import type { PrDetail } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { button, click, envelope, prDetail } from '@/lib/testing';
import { showPr } from '@/lib/testing/showPr';

beforeEach(() => localStorage.clear());

test('Merge confirms with the checks state, then squash-merges through the app caller', async () => {
  let state: PrDetail['state'] = 'open';
  const { byTestId, calls } = await showPr(() => prDetail({ state }), {
    'prs merge': () => {
      state = 'merged';
      return envelope({ project: 'storefront', number: 477, method: 'squash', receipt: null });
    },
  });
  const merges = () => calls.filter((c) => c[2] === 'merge').map((c) => c.slice(3));
  await click(button('Squash and merge'));
  expect(byTestId('merge-pr-dialog')[0]?.textContent).toContain('Its checks pass.');
  await click(button('Cancel'));
  expect(merges()).toEqual([]);

  await click(button('Squash and merge'));
  await click(
    document.querySelector<HTMLButtonElement>('[data-testid="confirm-merge-pr"]') ?? undefined,
  );
  expect(merges()).toEqual([['--caller', 'app', '--squash', '--', 'storefront', '477']]);
  // Read again, the merged PR offers no Merge.
  expect(calls.filter((c) => c[2] === 'show')).toHaveLength(2);
  expect(byTestId('merge-pr')).toHaveLength(0);
});

test('with failing checks the confirm is Merge anyway, which passes --yes', async () => {
  const { byTestId, calls } = await showPr(() => prDetail({ checks: 'failing' }), {
    'prs merge': () => envelope({ receipt: null }),
  });
  await click(button('Squash and merge'));
  expect(byTestId('merge-pr-dialog')[0]?.textContent).toContain('Its checks are failing.');
  await click(button('Merge anyway'));
  expect(calls.find((c) => c[2] === 'merge')).toContain('--yes');
});

test('Merge when checks pass turns on auto-merge, then the PR offers Cancel auto-merge', async () => {
  let autoMerge: PrDetail['autoMerge'] = null;
  const { byTestId, calls } = await showPr(() => prDetail({ checks: 'pending', autoMerge }), {
    'prs merge': (args) => {
      autoMerge = args.includes('--auto') ? 'rebase' : null;
      return envelope({ receipt: null });
    },
  });
  const merges = () => calls.filter((c) => c[2] === 'merge').map((c) => c.slice(3));
  await click(
    document.querySelector<HTMLButtonElement>('[data-testid="merge-method"]') ?? undefined,
  );
  await click(
    document.querySelector<HTMLElement>('[data-testid="merge-method-rebase"]') ?? undefined,
  );
  await click(
    document.querySelector<HTMLButtonElement>('[data-testid="merge-method"]') ?? undefined,
  );
  await click(document.querySelector<HTMLElement>('[data-testid="merge-when-ready"]') ?? undefined);
  await click(button('Merge when checks pass'));
  expect(byTestId('merge-pr-dialog')[0]?.textContent).toContain(
    'GitHub merges it (Rebase and merge) once its required checks and reviews pass.',
  );
  await click(
    document.querySelector<HTMLButtonElement>('[data-testid="confirm-merge-pr"]') ?? undefined,
  );
  expect(merges()).toEqual([['--caller', 'app', '--auto', '--rebase', '--', 'storefront', '477']]);
  // Read again, auto-merge is on: no Merge, but the method and Cancel auto-merge.
  expect(byTestId('merge-pr')).toHaveLength(0);
  expect(byTestId('auto-merge-on')[0]?.textContent).toContain('Rebase and merge');
  await click(button('Cancel auto-merge'));
  expect(merges()[1]).toEqual(['--caller', 'app', '--disable-auto', '--', 'storefront', '477']);
  expect(byTestId('auto-merge-on')).toHaveLength(0);
  expect(byTestId('merge-pr')).toHaveLength(1);
});

test('only an open GitHub PR offers Merge', async () => {
  const { byTestId } = await showPr(() => prDetail({ provider: 'bitbucket' }));
  expect(byTestId('merge-pr')).toHaveLength(0);
  await showPr(() => prDetail({ state: 'closed' }));
  expect(button('Squash and merge')).toBeUndefined();
});
