import { expect, test } from 'vitest';
import { keyOf, withKey, withoutKey } from './sendKeyMap';

test('a send with no answer yet keeps its key, and any other send gets its own', () => {
  const keys = withKey({}, 'mac:item:t1', 'first', 'Use metres\nplease');
  expect(keyOf(keys, 'mac:item:t1', 'Use metres\nplease', 'next')).toBe('first');
  expect(keyOf(keys, 'mac:item:t1', 'Use feet', 'next')).toBe('next');
  expect(keyOf(keys, 'mac:item:t2', 'Use metres\nplease', 'next')).toBe('next');
  const again = 'Use metres\nplease';
  expect(keyOf(withoutKey(keys, 'mac:item:t1', 'first'), 'mac:item:t1', again, 'next')).toBe(
    'next',
  );
  // A late answer to an older send leaves the newer one's key.
  expect(withoutKey(keys, 'mac:item:t1', 'older')).toBe(keys);
});
