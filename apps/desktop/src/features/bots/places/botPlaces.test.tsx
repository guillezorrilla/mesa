// @vitest-environment happy-dom

import type { Bot } from '@mesa/core';
import { act } from 'react';
import { beforeEach, expect, test } from 'vitest';
import { click, testBot } from '@/lib/testing';
import { envelope } from '@/lib/testing/replies';
import { button, named, show } from '../botsFixture';
import { botOrder, rowsOf } from './botOrder';

beforeEach(() => localStorage.clear());

/** `count` invented bots: every fourth has no project, the rest are on one of three. */
const invented = (count: number) =>
  Array.from({ length: count }, (_, at) =>
    testBot(`bot-${at + 1}`, {
      project: at % 4 === 3 ? undefined : ['tide-pool', 'lantern-cove', 'harbor'][at % 4],
    }),
  );
const names = (bots: readonly Bot[]) => bots.map(({ name }) => name);
const rows = () =>
  [...document.querySelectorAll<HTMLElement>('[data-testid="sidebar-bot"]')].map(
    (row) => row.dataset.bot,
  );
const more = async (bot: string, item: string) => {
  await click(named(`More actions for ${bot}`));
  await click(button(item));
};
const key = (type: string, init: KeyboardEventInit) =>
  act(async () => {
    window.dispatchEvent(new KeyboardEvent(type, init));
  });

test('pinned bots come first, then one list or a group for each project, none last', () => {
  const bots = [testBot('pinned', { pin: 1, project: 'harbor' }), ...invented(5)];
  expect(names(rowsOf(botOrder(bots, false)))).toEqual(names(bots));
  const order = botOrder(bots, true, ['harbor', '']);
  expect(order.groups.map(({ project, folded }) => [project, folded])).toEqual([
    ['harbor', true],
    ['lantern-cove', false],
    ['tide-pool', false],
    [undefined, true],
  ]);
  expect(names(rowsOf(order))).toEqual(['pinned', 'bot-2', 'bot-1', 'bot-5']);
});

for (const count of [1, 3, 25])
  test(`${count} bots are one plain list until something is used`, async () => {
    await show(invented(count));
    expect(rows()).toHaveLength(count);
    expect(document.querySelectorAll('[aria-label="Pinned bots"], kbd')).toHaveLength(0);
    expect(document.querySelectorAll('[data-testid="bot-project"]')).toHaveLength(0);
  });

test('a bot is pinned from its menu and moves with Option+Arrow, each saved in order', async () => {
  let bots = invented(3);
  const pins = (args: readonly string[]) => {
    const pinned = args.slice(args.indexOf('--') + 1);
    bots = bots.map((bot) => {
      const at = pinned.indexOf(bot.name);
      return { ...bot, pin: at < 0 ? undefined : at + 1 };
    });
    bots.sort((a, b) => (a.pin ?? 99) - (b.pin ?? 99));
    return envelope({ pinned });
  };
  const { asked, byTestId } = await show(bots, [], {
    'bots pins': pins,
    'bots list': () => envelope(bots),
  });
  await more('Bot 3', 'Pin to top');
  await more('Bot 2', 'Pin to top');
  expect(rows()).toEqual(['bot-3', 'bot-2', 'bot-1']);
  await act(async () => {
    byTestId('sidebar-bot')[1]?.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'ArrowUp', altKey: true, bubbles: true }),
    );
  });
  expect(rows()).toEqual(['bot-2', 'bot-3', 'bot-1']);
  await more('Bot 2', 'Unpin');
  await more('Bot 3', 'Unpin');
  expect(asked('bots pins').map((args) => args.slice(3))).toEqual([
    ['--', 'bot-3'],
    ['--', 'bot-3', 'bot-2'],
    ['--', 'bot-2', 'bot-3'],
    ['--', 'bot-3'],
    ['--none'],
  ]);
});

test('25 bots by project: a folded group says how many need the person and stays folded', async () => {
  const bots = invented(25).map((bot) =>
    bot.project === 'harbor' ? { ...bot, needsYou: { count: 2, sessions: [] } } : bot,
  );
  const grouped = { 'config get': () => envelope({ sidebar: { botsByProject: true } }) };
  await show(bots, [], { ...grouped, config: grouped['config get'] });
  const groups = () =>
    [...document.querySelectorAll<HTMLElement>('[data-testid="bot-project"]')].map(
      (group) => group.querySelector('button')?.textContent,
    );
  expect(groups()).toEqual(['harbor', 'lantern-cove', 'tide-pool', 'No project']);
  await click(
    document.querySelector<HTMLElement>('[data-testid="bot-project"] button') ?? undefined,
  );
  expect(groups()[0]).toBe('harbor6 need you6');
  expect(rows()).toHaveLength(19);
  await show(bots, [], { ...grouped, config: grouped['config get'] });
  expect(groups()[0]).toBe('harbor6 need you6');
});

test("while the key's modifiers are held the first nine rows show their number", async () => {
  await show(invented(25));
  const numbers = () => [...document.querySelectorAll('kbd')].map((each) => each.textContent);
  await key('keydown', { key: 'Meta', metaKey: true });
  expect(numbers()).toEqual([]);
  await key('keydown', { key: 'Alt', metaKey: true, altKey: true });
  expect(numbers()).toEqual(['1', '2', '3', '4', '5', '6', '7', '8', '9']);
  await key('keyup', { key: 'Alt', metaKey: true });
  expect(numbers()).toEqual([]);
});
