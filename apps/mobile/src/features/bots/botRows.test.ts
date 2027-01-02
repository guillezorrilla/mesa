import { callResults } from '@mesa/core/phone';
import { expect, test } from 'vitest';
import { tabBarHidden } from '../../lib/tabBarHidden';
import { botTarget, itemTarget, memberTarget, visibleBots } from './botRows';

test('a bot and every Home target keep their Mac even when two Macs reuse ids', () => {
  const {
    bots: [bot],
  } = callResults.bots.parse({
    bots: [
      {
        id: 'b1',
        name: 'scout',
        purpose: 'Watch tides',
        home: 'home0001',
        needsYou: 1,
        needs: [{ id: 't1', title: 'Ship?', gate: 'g1', session: 'work0001' }],
        inProgress: [{ id: 't2', title: 'Test', session: 'work0002' }],
      },
    ],
  });
  const rows = ['studio', 'laptop'].map((mac) => ({ ...bot, mac }));
  const filter = { query: '', unreadOnly: false };
  expect(visibleBots([], filter)).toEqual([]);
  expect(visibleBots(rows, filter)).toEqual(rows);
  expect(visibleBots(rows, { ...filter, project: 'tides' })).toEqual([]);
  const mac = 'laptop';
  expect(visibleBots(rows, { ...filter, mac })).toEqual([rows[1]]);
  expect(botTarget(mac, bot.needs[0])).toEqual({
    pathname: '/agents/gates/[id]',
    params: { mac, id: 'g1' },
  });
  expect(botTarget(mac, bot.inProgress[0])).toEqual({
    pathname: '/agents/[id]',
    params: { mac, id: 'work0002' },
  });
  expect(botTarget(mac, { session: bot.home })).toEqual({
    pathname: '/agents/[id]',
    params: { mac, id: 'home0001' },
  });
  expect(botTarget(mac, { session: null })).toBeUndefined();
  // A Mac with item pages gives the item's number, which comes before its gate and its session.
  expect(botTarget(mac, { ...bot.needs[0], number: 4 })).toEqual({
    pathname: '/agents/bots/items/[item]',
    params: { mac, item: 't1' },
  });
  // A bot of a group opens what it asks, before its chat.
  expect(memberTarget(mac, { need: { ...bot.needs[0], number: 4 }, session: 'home0001' })).toEqual(
    itemTarget(mac, 't1'),
  );
  expect(memberTarget(mac, { session: 'home0001' })?.pathname).toBe('/agents/[id]');
  for (const screen of ['[bot]', 'chat/[bot]', 'groups/[group]', 'items/[item]'])
    expect(tabBarHidden(`agents/bots/${screen}`.split('/'))).toBe(true);
});
