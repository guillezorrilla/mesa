import { expect, test } from 'vitest';
import { titleParts } from './itemTitle';

const rest = 'useGauge stalled on shard 2 (#96), then 2 sign-in flows failed. No timeout (was #94)';

test.each([
  ['Nightly #95 failed:', rest],
  ['The nightly failed.', 'The gauge stalled on shard 2, then 2 sign-in flows failed in a row'],
])('a long title leads with its first clause: %s', (headline, after) => {
  expect(titleParts(`${headline} ${after}`)).toEqual({ headline, rest: after });
});

test.each([
  ['short', 'Nightly failed: gauge stalled'],
  ['with no break', 'High water '.repeat(10).trim()],
  [
    'with a break in brackets and after an abbreviation',
    'Checkout fails (error: card declined) for every customer who pays from the St. Louis store on iOS',
  ],
  [
    'with a break in a quote',
    'The gauge page says "error: no reading" for each station that was added after the last release',
  ],
])('a title %s stays whole', (_, title) => {
  expect(titleParts(title)).toEqual({ headline: title });
});
