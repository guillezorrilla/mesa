// @vitest-environment happy-dom
import type { PrList, PrRow } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { App } from '@/app/App';
import {
  click,
  envelope,
  fakeBridge,
  fill,
  goToSessions,
  labelled,
  PR_ROWS,
  prDetail,
  prRow,
  renderWithMesa,
  tab,
} from '@/lib/testing';
import { box } from '@/lib/testing/showPr';

beforeEach(() => localStorage.clear());

const answered = prRow({
  number: 477,
  title: 'Cache menu images at the edge',
  reason: 'replies',
  bucket: 'updated',
});
const other = prRow({ number: 52, title: 'Refuse a long boat' });

/** The app on `prs()`, read again when the window is back after a while. */
async function app(prs: () => PrRow[] = () => [answered, other]) {
  const { bridge } = fakeBridge({
    prs: () => envelope({ prs: prs(), blocked: [], problems: [], quiet: [] } satisfies PrList),
    'prs show': () => envelope(prDetail()),
    'prs diff': () => envelope({ rows: PR_ROWS }),
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  const reviews = () => click(byTestId('nav-reviews')[0]);
  await reviews();
  return { byTestId, reviews };
}
const filter = () =>
  document.querySelector<HTMLInputElement>('input[aria-label="Filter pull requests"]');
const picked = (name: string) => tab(name)?.getAttribute('aria-selected');

test('Reviews comes back to the list with its tab, search and scroll, from a session and from a pull request', async () => {
  const { byTestId, reviews } = await app();
  await click(tab('Your turn'));
  await fill(filter(), 'menu');
  const [list] = byTestId('reviews-list');
  if (list) list.scrollTop = 30;
  const asLeft = () => [
    byTestId('reviews-list')[0] === list,
    list?.scrollTop,
    filter()?.value,
    list?.closest('[style*="display: none"]') === null,
  ];
  await goToSessions();
  expect(asLeft().at(-1)).toBe(false);
  await reviews();
  expect(asLeft()).toEqual([true, 30, 'menu', true]);
  await click(byTestId('pr-row')[0]);
  await click(byTestId('back-to-reviews')[0]);
  expect(asLeft()).toEqual([true, 30, 'menu', true]);
});

test('a pull request comes back with its tab and the words not saved, and takes no keyboard', async () => {
  const { byTestId, reviews } = await app();
  await click(byTestId('pr-row')[0]);
  await click(labelled('Comment on line 41'));
  await fill(box('Comment on line 41'), 'One key for both?');
  await click(tab('About'));
  await goToSessions();
  // As a browser does with what is hidden.
  (document.activeElement as HTMLElement | null)?.blur();
  await reviews();
  expect(box('Comment on line 41')?.value).toBe('One key for both?');
  expect(document.activeElement).not.toBe(box('Comment on line 41'));
  expect(picked('About')).toBe('true');
});

test('a pull request that left the list gives way to it', async () => {
  let rows = [answered, other];
  const { byTestId, reviews } = await app(() => rows);
  await click(byTestId('pr-row')[0]);
  await goToSessions();
  await reviews();
  expect(byTestId('pr-screen')).toHaveLength(1);
  await goToSessions();
  rows = [other];
  const now = Date.now;
  Date.now = () => now() + 10 * 60_000;
  await act(async () => void window.dispatchEvent(new Event('focus')));
  Date.now = now;
  await reviews();
  expect(byTestId('pr-screen')).toHaveLength(0);
  expect(byTestId('pr-row')).toHaveLength(1);
});
