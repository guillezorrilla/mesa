// @vitest-environment happy-dom
import type { Config, TreeRow } from '@mesa/core';
import { beforeEach, expect, test } from 'vitest';
import { click, envelope, fakeBridge, managedRow, renderWithMesa } from '@/lib/testing';
import { ChatTip } from './ChatTip';

beforeEach(() => localStorage.clear());

/** The tip over `row` in Terminal, with Chat not yet offered. */
async function show(row: TreeRow) {
  const base = ((await fakeBridge().bridge(['--json', 'config'])) as { data: Config }).data;
  const { bridge, calls } = fakeBridge({
    config: () => envelope({ ...base, onboarding: { ...base.onboarding, chatTip: 'pending' } }),
    'config set': () => envelope({}),
  });
  const chats: string[] = [];
  const byTestId = await renderWithMesa(
    <ChatTip row={row} terminal onChat={() => chats.push(row.id)} />,
    bridge,
  );
  const sets = () => calls.filter((args) => args[2] === 'set').map((args) => args.slice(-2));
  return { tip: byTestId('chat-tip')[0], chats, sets };
}
const later = (n: number, more = {}) =>
  managedRow(`aaaaaaa${n}`, { startedAt: new Date(Date.now() + n * 1000).toISOString(), ...more });
const button = (tip: HTMLElement | undefined, text: string) =>
  [...(tip?.querySelectorAll('button') ?? [])].find((each) => each.textContent === text);

test('the fifth new session opened in Terminal offers Chat, for it or for every new one', async () => {
  // One from before Mesa looked is not new.
  await show(managedRow('bbbbbbbb', { startedAt: '2026-01-01T09:00:00.000Z' }));
  for (const n of [1, 2, 3, 4]) expect((await show(later(n))).tip).toBeUndefined();
  expect((await show(later(4))).tip).toBeUndefined();
  const { tip, chats, sets } = await show(later(5));
  expect(tip?.textContent).toContain('Try this session in Chat');
  await click(button(tip, 'Always use Chat'));
  expect(chats).toEqual(['aaaaaaa5']);
  expect(sets()).toEqual([
    ['terminal.sessionView', '"structured"'],
    ['onboarding.chatTip', '"dismissed"'],
  ]);
});

test('sessions a bot, another session or an automation started do not count', async () => {
  await show(managedRow('bbbbbbbb', { startedAt: '2026-01-01T09:00:00.000Z' }));
  for (const n of [1, 2, 3]) await show(later(n, { bot: 'scout' }));
  for (const n of [4, 5, 6]) await show(later(n, { parent: 'bbbbbbbb' }));
  for (const n of [1, 2, 3])
    await show(later(n, { automation: { rule: 'new-ticket', run: '01JQXW5P7H2Z9V4B6N8M0K3RST' } }));
  expect((await show(later(7))).tip).toBeUndefined();
});
