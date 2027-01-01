// @vitest-environment happy-dom
import type { BotWait } from '@mesa/core';
import { act } from 'react';
import { expect, it } from 'vitest';
import { envelope, testItem } from '@/lib/testing';
import { group, named, openPage, panel, showPanel } from '../panelTesting';

const wait: BotWait = {
  id: 'w1a2b3c4',
  for: 'checks',
  note: 'Ask for a review',
  reason: 'Waiting for the checks of pull request #7',
  pr: 7,
  url: 'https://github.com/acme/web/pull/7',
  expiresAt: '2999-01-09T09:00:00.000Z',
  item: 't-41',
  number: 41,
  createdAt: '2026-01-02T09:00:00.000Z',
};

it('lists what the bot waits for and cancels one', async () => {
  const held = {
    ...wait,
    id: 'w2',
    note: 'Post the tide report',
    ended: 'its time came',
    held: 'waiting for session aaaaaaaa: it is working',
  };
  const { asked } = await showPanel(
    { detail: { waits: [wait, held] } },
    { 'bots waits cancel': () => envelope({ cancelled: wait.id }) },
  );
  // Home lists them with its rules too.
  expect(group('Automations')?.textContent).toContain('Ask for a review');
  await openPage('Schedule');
  expect(group('Waits')?.textContent).toContain(
    'Waiting for the checks of pull request #7, for item #41',
  );
  expect(group('Waits')?.textContent).toContain('Over, waiting for session aaaaaaaa');
  await act(async () => named('Cancel the wait: Ask for a review')?.click());
  expect(asked('bots waits cancel')[0]).toEqual(expect.arrayContaining(['scout', 'w1a2b3c4']));
});

it('shows an item that waits as Waiting, with the reason', async () => {
  const item = testItem(41, 'Tide chart shows metres', {
    group: 'inProgress',
    state: 'running',
    waiting: wait,
  });
  await showPanel({ items: [item] });
  const row = panel()?.querySelector('[data-testid="item-row"]');
  expect(row?.querySelector('[aria-label="Waiting"]')).toBeTruthy();
  expect(row?.textContent).toContain(wait.reason);
  await openPage('Schedule');
  expect(group('Waits')).toBeNull();
});
