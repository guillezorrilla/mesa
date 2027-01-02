import type { BotGroup } from '@mesa/core';
import { expect, test } from 'vitest';
import type { Bots } from '../useBots';
import { liveTurns } from './groupActivity';

const at = '2026-12-31T09:00:00.000Z';
const row = (id: string, state: string, more: object) => ({
  id,
  managed: true,
  alive: true,
  bot: 'reef',
  lastState: { state, at },
  ...more,
});

test('a bot that works or asks outside its turn shows once, and another chat keeps its own', () => {
  const group = {
    members: ['scout', 'reef'],
    chat: 'g1',
    open: [{ bot: 'scout', state: 'running', at, session: 'aaaaaaaa' }],
  } as unknown as BotGroup;
  const sessions = [
    row('aaaaaaaa', 'working', { bot: 'scout', botChat: true, botGroup: 'g1' }),
    row('bbbbbbbb', 'waiting-permission', { home: true }),
    row('cccccccc', 'working', { botChat: true, botGroup: 'g1~2' }),
    row('dddddddd', 'idle', { home: true }),
    row('eeeeeeee', 'working', { bot: 'gull', home: true }),
  ];
  const shown = liveTurns(group, { sessions } as unknown as Bots);
  expect(shown.map((turn) => [turn.row?.id, turn.own])).toEqual([
    ['aaaaaaaa', undefined],
    ['bbbbbbbb', true],
  ]);
});
