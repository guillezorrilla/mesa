import { expect, test } from 'vitest';
import { describeTiming, timingOf } from './timing';

test('each choice makes its cron, and a saved cron opens on the choice that makes it', () => {
  for (const [cron, repeat] of [
    ['*/5 * * * *', 'interval'],
    ['0 * * * *', 'interval'],
    ['0 */6 * * *', 'interval'],
    ['30 8 * * *', 'daily'],
    ['0 9 * * 1-5', 'weekly'],
    ['5 10 * * 0,6', 'weekly'],
    ['0 17 * * 5', 'weekly'],
    ['*/2 * * * *', 'interval'],
    ['0 9 1 * *', 'monthly'],
    ['0 9-17 * * *', 'custom'],
  ] as const) {
    const fields = timingOf(cron);
    expect([cron, fields.mode]).toEqual([cron, repeat]);
    expect(describeTiming(fields).expression).toBe(cron);
  }
  const sunday = timingOf('0 9 * * 7');
  expect(describeTiming(sunday).expression).toBe('0 9 * * 0');
  expect(describeTiming({ ...sunday, time: '' }).error).toBeDefined();
  expect(describeTiming({ ...sunday, mode: 'interval', amount: '7' }).error).toBeDefined();
});
