import { expect, test } from 'vitest';
import { rowTitle } from './rowTitle';

test('a slug reads as its words, and a title stays as it is', () => {
  expect(rowTitle('spike-tide-api')).toBe('Spike tide api');
  expect(rowTitle('Fix the tide-chart zone')).toBe('Fix the tide-chart zone');
  expect(rowTitle('tides')).toBe('tides');
});
