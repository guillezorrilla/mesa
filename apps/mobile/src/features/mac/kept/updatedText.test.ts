import { expect, test } from 'vitest';
import { updatedText } from './updatedText';

test('a kept answer says how old it is', () => {
  const now = Date.parse('2026-12-25T12:00:00Z');
  expect(updatedText(now - 5000, now)).toBe('Updated just now');
  expect(updatedText(now - 3 * 60_000, now)).toBe('Updated 3 min ago');
  expect(updatedText(now - 3 * 60_000, now, 'Studio')).toBe('Studio updated 3 min ago');
  expect(updatedText(now - 2 * 3_600_000, now)).toBe('Updated 2h ago');
  expect(updatedText(now - 90 * 86_400_000, now)).toBe('Updated 3mo ago');
});
