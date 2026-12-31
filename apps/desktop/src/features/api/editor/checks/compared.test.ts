import { expect, test } from 'vitest';
import { checkOf, problemOf, wordsOf } from './check';

test('a comparison and a check turned around read as sentences and keep the path', () => {
  const compare = checkOf('jsonCompare', { kind: 'jsonPointer', value: '/items' });
  expect(wordsOf(compare)).toEqual(['/items', 'is above', '0']);
  expect(
    problemOf({ kind: 'jsonCompare', value: { pointer: '', relation: 'equal', than: Number.NaN } }),
  ).toBe('Enter a number.');
  const denied = checkOf('not', { kind: 'bodyContains', value: 'error' });
  expect(wordsOf(denied)).toEqual(['Body', 'not: contains', 'error']);
  expect(problemOf({ kind: 'not', value: { kind: 'bodyContains', value: '' } })).toBeTruthy();
  const matched = checkOf('jsonMatches', compare);
  expect(wordsOf(matched)).toEqual(['/items', 'matches', '/^[a-z]+$/']);
  expect(problemOf(matched)).toBeUndefined();
  expect(problemOf({ kind: 'jsonMatches', value: { pointer: '', pattern: '[a' } })).toBeTruthy();
  expect(problemOf(checkOf('jsonSchema'))).toBeUndefined();
  expect(problemOf({ kind: 'jsonSchema', value: { pointer: '', schema: '{' } })).toBeTruthy();
  // Neither has an opposite Mesa can run.
  expect(checkOf('not', compare)).toEqual({
    kind: 'not',
    value: { kind: 'jsonPointer', value: '/items' },
  });
});
