// @vitest-environment happy-dom
import type { AutomationRun } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, failure, fill, managedRow } from '@/lib/testing';
import { button, group, home, named, openTab, panel, showPanel as show } from '../panelTesting';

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

test('a separate chat is started, opened, closed and found again in the Chats tab', async () => {
  const chat = (id: string, name: string, more: object = {}) =>
    managedRow(id, { bot: 'scout', botChat: true, name, ...more });
  let blocked = true;
  const { asked, byTestId, views } = await show(
    {
      sessions: [
        home,
        chat('eeeeeeee', 'Tide sources'),
        chat('ffffffff', 'Old log', {
          sleeping: { at: '2026-12-15T10:00:00.000Z', closed: true },
        }),
      ],
    },
    {
      'bots chats start': () =>
        blocked
          ? failure('the guardrail asks first', 'guardrail_blocked', { verdict: 'ask' })
          : envelope({ session: 'cccccccc', title: 'Boats' }),
      'bots chats close': () => envelope({ session: 'eeeeeeee' }),
    },
  );
  await openTab('Chats');
  const open = () => group('Separate chats') ?? undefined;
  expect(open()?.textContent).not.toContain('Old log');
  await click(button('Tide sources', open()));
  expect(views).toEqual([{ kind: 'session', id: 'eeeeeeee' }]);
  await click(named('Close Tide sources'));
  expect(asked('bots chats close')).toEqual([['bots', 'chats', 'close', '--', 'eeeeeeee']]);
  await click(button('Closed chats'));
  await click(button('Old log', group('Closed chats') ?? undefined));
  expect(views.at(-1)).toEqual({ kind: 'session', id: 'ffffffff' });

  await click(button('New chat'));
  expect(byTestId('start-chat')[0]?.hasAttribute('disabled')).toBe(true);
  await fill(document.querySelector('#new-chat-text'), 'Count the boats');
  await click(byTestId('start-chat')[0]);
  expect(byTestId('new-chat-dialog')[0]?.textContent).toContain('the guardrail asks first');
  blocked = false;
  await click(byTestId('start-chat')[0]);
  expect(asked('bots chats start')).toEqual([
    ['bots', 'chats', 'start', '--', 'scout', 'Count the boats'],
    ['bots', 'chats', 'start', '--yes', '--', 'scout', 'Count the boats'],
  ]);
  expect(byTestId('new-chat-dialog')).toEqual([]);
  expect(views.at(-1)).toEqual({ kind: 'session', id: 'cccccccc' });
});

test('several separate chats are picked and closed at once, and one that stays open stays picked', async () => {
  const chat = (id: string, name: string) => managedRow(id, { bot: 'scout', botChat: true, name });
  const { asked } = await show(
    {
      sessions: [
        home,
        chat('dddddddd', 'Log'),
        chat('eeeeeeee', 'Tides'),
        chat('ffffffff', 'Boats'),
      ],
    },
    {
      'bots chats close': () =>
        envelope({
          items: [
            { session: 'eeeeeeee', ok: true },
            {
              session: 'ffffffff',
              ok: false,
              error: { code: 'usage', message: 'it is in a turn' },
            },
          ],
        }),
    },
  );
  await openTab('Chats');
  await click(button('Select'));
  await click(named('Pick Tides'));
  await click(named('Pick Boats'));
  await click(button('Close 2'));
  const [[, , , ...ids] = []] = asked('bots chats close');
  expect(ids).toEqual(['--', 'eeeeeeee', 'ffffffff']);
  expect(document.body.textContent).toContain('it is in a turn');
  expect(named('Pick Boats')?.getAttribute('aria-checked')).toBe('true');
  expect(named('Pick Tides')?.getAttribute('aria-checked')).toBe('false');
});

test('a chat that started without its message is opened and not started twice', async () => {
  const { asked, byTestId, views } = await show(
    { sessions: [home] },
    {
      'bots chats start': () => failure('no input yet', 'timeout', { session: 'cccccccc' }),
    },
  );
  await openTab('Chats');
  await click(button('New chat'));
  await fill(document.querySelector('#new-chat-text'), 'Count the boats');
  await click(byTestId('start-chat')[0]);
  expect(views).toEqual([]);
  await click(button('Open chat'));
  expect(views).toEqual([{ kind: 'session', id: 'cccccccc' }]);
  expect(asked('bots chats start')).toHaveLength(1);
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

test('a chat or a worker is found by its title or by what was said, and opened', async () => {
  const { asked, views } = await show(
    {},
    {
      'bots chats': () =>
        envelope({
          bot: 'scout',
          truncated: true,
          chats: [
            { id: 'eeeeeeee', name: 'Tide sources', what: 'chat', at: '2026-12-14T09:00:00.000Z' },
            {
              id: 'bbbbbbbb',
              name: 'Fix the clock',
              what: 'worker',
              at: '2026-12-13T09:00:00.000Z',
              said: { role: 'assistant', at: null, excerpt: 'The tide table is off' },
            },
          ],
        }),
    },
  );
  await openTab('Chats');
  await fill(named('Find a chat or a worker') as HTMLInputElement, 'tide');
  await act(() => new Promise((done) => setTimeout(done, 350)));
  expect(asked('bots chats')).toEqual([['bots', 'chats', '--search=tide', '--', 'scout']]);
  const found = named('Chats found');
  expect([...(found?.querySelectorAll('li') ?? [])].map((row) => row.textContent)).toEqual([
    expect.stringContaining('Separate chat'),
    expect.stringContaining('The tide table is off'),
  ]);
  expect(panel()?.textContent).toContain('were not searched');
  await click(button('Fix the clock', found));
  expect(views).toEqual([{ kind: 'session', id: 'bbbbbbbb' }]);
});
