import { callResults } from '@mesa/core/phone';
import { expect, test } from 'vitest';
import { scheduleLines } from './scheduleRows';

test('a schedule is in the order of the Mac, with what was never set as off', () => {
  const rule = {
    on: true,
    when: 'Every day at 9:00 AM',
    timed: true,
    next: null,
    last: null,
    runs: [],
  };
  const schedule = callResults['bot-schedule'].parse({
    paused: false,
    installed: true,
    aimed: true,
    rules: [
      { ...rule, name: 'scout daily', preset: 'daily' },
      { ...rule, name: 'tides' },
      { ...rule, name: 'reviews', timed: false },
    ],
    waits: [],
    look: {
      every: 'morning',
      weekdays: true,
      next: null,
      last: { at: '2026-01-02T08:00:00.000Z', outcome: 'skipped', reason: 'budget' },
    },
  });
  const { automations, own, look } = scheduleLines(schedule);
  expect(automations.map(({ name, kind }) => [name, kind])).toEqual([
    ['tides', 'clock'],
    ['reviews', 'event'],
  ]);
  expect(own.map(({ name, on }) => [name, on])).toEqual([
    ['Heartbeat', false],
    ['Daily check-in', true],
    ['Weekly check-in', false],
    ['Monthly check-in', false],
  ]);
  expect([look.when, look.on, look.last?.reason]).toEqual([
    'Each morning, weekdays',
    true,
    'it had spent its weekly budget',
  ]);
  const off = scheduleLines({ ...schedule, look: { ...schedule.look, every: 'off' } }).look;
  expect([off.when, off.on]).toEqual([undefined, false]);
});
