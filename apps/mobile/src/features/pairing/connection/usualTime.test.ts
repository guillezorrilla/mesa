import { expect, test } from 'vitest';
import { callLog, type LineEvent, type LoggedCall } from '../../mac/callLog';
import { timeParts, usualTime } from './usualTime';

const call = (ms: number, outcome: LoggedCall['outcome'] = 'answered'): LineEvent => ({
  kind: 'call',
  at: 0,
  method: 'sessions',
  ms,
  path: 'lan',
  outcome,
});

test('the usual time is the median of the answered calls', () => {
  expect(usualTime([call(10_000, 'timeout')])).toBeUndefined();
  expect(usualTime([call(90), call(10), call(10_000, 'timeout'), call(40)])).toBe(40);
  expect(usualTime([call(42, 'failed')])).toBe(42);
  expect(usualTime([call(10), call(40)])).toBe(25);
});

test('a request that fails on the phone is logged but does not time the Mac', async () => {
  const log = callLog(() => 0);
  const error = new Error('request too large');
  await expect(
    log.timed(
      'send',
      () => 'lan',
      () => {
        throw error;
      },
    ),
  ).rejects.toBe(error);
  expect(log.events()).toMatchObject([{ outcome: 'local' }]);
  expect(usualTime([...log.events(), call(42, 'failed')])).toBe(42);
});

test('a time reads in ms, and in seconds from one second', () => {
  expect(timeParts(42)).toEqual(['42', 'ms']);
  expect(timeParts(1340)).toEqual(['1.3', 's']);
});
