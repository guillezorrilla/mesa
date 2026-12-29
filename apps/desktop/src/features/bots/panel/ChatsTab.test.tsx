// @vitest-environment happy-dom
import type { AutomationRun } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, managedRow } from '@/lib/testing';
import { button, group, home, openTab, panel, showPanel as show } from './panelTesting';

beforeEach(() => localStorage.clear());

const run = (id: string, day: number, extra: object) =>
  ({
    id,
    rule: { id: 'r', name: 'morning-digest', bot: 'scout', run: 'ask' },
    trigger: { kind: 'schedule', at: `2026-12-${day}T09:00:00.000Z` },
    status: 'completed',
    ...extra,
  }) as unknown as AutomationRun;

test("its Home chat, its Slack threads and its rules' runs, newest first, each opening beside the chat", async () => {
  const { runs, views } = await show(
    {
      sessions: [
        home,
        managedRow('eeeeeeee', {
          bot: 'scout',
          name: 'Slack: Wren (U0WREN)',
          slack: { channel: 'C0COVE', thread: '1.1' },
        }),
      ],
    },
    {
      'automations status': () =>
        envelope({
          loaded: true,
          installed: true,
          runs: [
            run('old', 13, { result: { session: 'aaaaaaaa' } }),
            run('new', 14, { status: 'failed', reason: 'the Mac was off' }),
            run('other', 15, { rule: { id: 'x', name: 'tide', bot: 'tide-watch' } }),
          ],
        }),
    },
  );
  await openTab('Chats');
  expect(button('Home chat')).toBeDefined();
  await click(button('Slack: Wren', group('Slack threads') ?? undefined));
  expect(views).toEqual([{ kind: 'session', id: 'eeeeeeee' }]);
  const rows = [...(group('Runs')?.querySelectorAll('li') ?? [])];
  expect(rows.map((row) => row.textContent)).toEqual([
    expect.stringContaining('Failed: the Mac was off'),
    expect.stringContaining('morning-digest'),
  ]);
  await click(rows[1]?.querySelector('button') ?? undefined);
  // The thread's own chat, over a run shown in its place.
  expect(runs.shift()).toEqual(['eeeeeeee']);
  expect(runs[0]?.[0]).toBe('aaaaaaaa');
  expect(runs[0]?.[1]).toMatchObject({ id: 'old', name: 'morning-digest' });
  expect(button('Home chat', panel())?.className).toContain('bg-picked');
  // Its Home chat shows the chat itself, not the run left open beside it.
  await click(button('Home chat', panel()));
  expect(runs[1]).toEqual(['aaaaaaaa']);
});

test('a check opens its own transcript from Home and Chats even after it sleeps', async () => {
  const check = managedRow('cccccccc', {
    bot: 'scout',
    automation: { rule: 'morning-digest', run: 'latest' },
    name: 'Check: morning-digest',
    // The sleeping marker can reach the board before its last working state clears.
    sleeping: { at: '2026-12-15T10:00:00.000Z' },
    lastReply: { at: '2026-12-15T09:05:00.000Z', text: 'Two builds recovered' },
  });
  const { runs, views } = await show(
    { sessions: [home, check] },
    {
      'automations status': () =>
        envelope({
          loaded: true,
          installed: true,
          runs: [
            run('archived', 13, {
              rule: { name: 'old-check', bot: 'scout', run: 'ask' },
              result: { session: 'dddddddd', check: 'started' },
            }),
            run('latest', 15, {
              rule: { name: 'morning-digest', bot: 'old-name', run: 'ask' },
              status: 'done',
              result: { session: check.id, check: 'started' },
            }),
          ],
        }),
    },
  );
  expect(group('Latest checks')?.textContent).toContain('Two builds recovered');
  await click(button('Check: morning-digest', group('Latest checks') ?? undefined));
  await openTab('Chats');
  await click(button('morning-digest', group('Runs') ?? undefined));
  await click(button('old-check', group('Runs') ?? undefined));
  expect(runs).toEqual([[check.id], [check.id], ['dddddddd']]);
  expect(views).toEqual([
    { kind: 'session', id: check.id },
    { kind: 'session', id: check.id },
    { kind: 'session', id: 'dddddddd' },
  ]);
});
