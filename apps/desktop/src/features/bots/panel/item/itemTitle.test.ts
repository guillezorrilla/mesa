import { expect, test } from 'vitest';
import { titleParts } from './itemTitle';

test('a long title leads with its first clause, and nothing but the break between is dropped', () => {
  const rest =
    'the gauge stalled on shard 2 (#96), then 2 sign-in flows failed. No timeout (was #94)';
  expect(titleParts(`Nightly #95 failed: ${rest}`)).toEqual({
    headline: 'Nightly #95 failed',
    rest,
  });
  expect(titleParts('Nightly failed: gauge stalled')).toEqual({
    headline: 'Nightly failed: gauge stalled',
  });
  const unbroken = 'High water '.repeat(10).trim();
  expect(titleParts(unbroken)).toEqual({ headline: unbroken });
});
