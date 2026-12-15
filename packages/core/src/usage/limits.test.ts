import { expect, test } from 'vitest';
import { limitStatusText, limitTone, spanText } from './limits.js';

test('a limit is amber from 80 percent and red from 95', () => {
  expect([79, 80, 94.9, 95, 100].map(limitTone)).toEqual([
    'normal',
    'amber',
    'amber',
    'red',
    'red',
  ]);
});

test('a span reads to the minute, days and hours past a day', () => {
  expect(spanText(-5)).toBe('0m');
  expect(spanText(5 * 60_000 + 59_000)).toBe('5m');
  expect(spanText((2 * 60 + 14) * 60_000)).toBe('2h 14m');
  expect(spanText(((4 * 24 + 2) * 60 + 30) * 60_000)).toBe('4d 2h');
});

test('an agent with no numbers says why in words, never a zero', () => {
  expect(limitStatusText({ status: 'loading' })).toBe('Loading usage...');
  expect(limitStatusText({ status: 'not-signed-in' })).toBe('Not signed in');
  expect(limitStatusText({ status: 'unavailable', reason: 'agy 1.1.4 is older than 1.1.11' })).toBe(
    'Usage unavailable: agy 1.1.4 is older than 1.1.11',
  );
  expect(limitStatusText({ status: 'no-data' })).toBe('No usage data');
  expect(limitStatusText({ status: 'no-data', reason: 'Reset since the last reading' })).toBe(
    'Reset since the last reading',
  );
});
