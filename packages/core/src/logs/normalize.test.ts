import { expect, test } from 'vitest';
import { normalizedMessage } from './normalize.js';

test('ids, uuids, dates and quoted values vary; paths and words stay', () => {
  expect(normalizedMessage('GET /tides/LC-04 502 1840ms at 2026-05-06T07:12:44Z')).toBe(
    'GET /tides/LC-# # #ms at #',
  );
  expect(normalizedMessage('user \'alice\' failed with "code red"')).toBe('user # failed with #');
});
