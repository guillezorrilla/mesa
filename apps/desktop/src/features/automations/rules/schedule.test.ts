import { expect, test } from 'vitest';
import { cronOf, scheduleOf } from './schedule';

const made = (fields: Record<string, string>) => {
  const data = new FormData();
  for (const [name, value] of Object.entries(fields)) data.set(name, value);
  return cronOf(data);
};

test('each choice makes its cron, and a saved cron opens on the choice that makes it', () => {
  for (const [cron, repeat] of [
    ['*/5 * * * *', 'every'],
    ['0 * * * *', 'every'],
    ['0 */6 * * *', 'every'],
    ['30 8 * * *', 'daily'],
    ['0 9 * * 1-5', 'weekdays'],
    ['5 10 * * 0,6', 'weekends'],
    ['0 17 * * 5', 'weekly'],
    ['*/2 * * * *', 'custom'],
    ['0 9 1 * *', 'custom'],
    ['0 9-17 * * *', 'custom'],
  ] as const) {
    const fields = scheduleOf(cron);
    expect([cron, fields.repeat]).toEqual([cron, repeat]);
    expect(made(fields)).toBe(cron);
  }
  expect(made(scheduleOf())).toBe('0 9 * * *');
  expect(made(scheduleOf('0 9 * * 7'))).toBe('0 9 * * 0');
  expect(made({ ...scheduleOf(), time: '' })).toBe('');
});
