// @vitest-environment happy-dom
import type { PrList, PrRow } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { App } from '@/app/App';
import {
  button,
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
  sessions: [{ id: 'rev00001', name: 'Review #477', agent: 'claude', as: 'review' }],
});
const other = prRow({ number: 52, title: 'Refuse a long boat' });

/** The app on `prs()`, read again when the window is back after a while. */
async function app(
  prs: () => PrRow[] = () => [answered, other],
  blocked: () => PrList['blocked'] = () => [],
  pr = prDetail(),
) {
  const { bridge } = fakeBridge({
    prs: () =>
      envelope({ prs: prs(), blocked: blocked(), problems: [], quiet: [] } satisfies PrList),
    'prs show': () => envelope(pr),
    'prs diff': () => envelope({ rows: PR_ROWS }),
    'prs start': () => envelope({ session: 'rev00007', existing: false, mode: 'drafts' }),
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
  await click(byTestId('pr-session')[0]?.querySelector('button') ?? undefined);
  expect(asLeft().at(-1)).toBe(false);
  await reviews();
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

test('a pull request opened on an answer lands there once, not again on coming back', async () => {
  const { byTestId, reviews } = await app(
    () => [answered, other],
    () => [],
    // The answered comment is on a file the diff does not have.
    prDetail({ threads: prDetail().threads.map((each) => ({ ...each, path: 'src/gone.ts' })) }),
  );
  await click(button('Read the answers'));
  await click(tab('About'));
  await goToSessions();
  await reviews();
  expect(byTestId('pr-screen')).toHaveLength(1);
  expect(picked('About')).toBe('true');
});

test('a pull request whose review was started comes back, and does not open the session again', async () => {
  const { byTestId, reviews } = await app();
  await click(byTestId('pr-row')[0]);
  // The kept list, hidden, has one on each row.
  await click(byTestId('start-review').at(-1));
  const shows = () => byTestId('pr-screen')[0]?.closest('[style*="display: none"]') === null;
  expect(shows()).toBe(false);
  await reviews();
  expect(shows()).toBe(true);
});

test('a pull request that left the list gives way to it, not one whose tool is signed out', async () => {
  let rows = [answered, other];
  let blocked: PrList['blocked'] = [];
  const { byTestId, reviews } = await app(
    () => rows,
    () => blocked,
  );
  let later = 0;
  const readAgain = async () => {
    const now = Date.now;
    later += 10 * 60_000;
    Date.now = () => now() + later;
    await act(async () => void window.dispatchEvent(new Event('focus')));
    Date.now = now;
  };
  await click(byTestId('pr-row')[0]);
  await goToSessions();
  await reviews();
  expect(byTestId('pr-screen')).toHaveLength(1);
  await goToSessions();
  rows = [];
  blocked = [
    {
      project: answered.project,
      provider: 'github',
      cli: 'gh',
      state: 'unauthenticated',
      next: '',
    },
  ];
  await readAgain();
  await reviews();
  expect(byTestId('pr-screen')).toHaveLength(1);
  await goToSessions();
  rows = [other];
  blocked = [];
  await readAgain();
  await reviews();
  expect(byTestId('pr-screen')).toHaveLength(0);
  expect(byTestId('pr-row')).toHaveLength(1);
});
