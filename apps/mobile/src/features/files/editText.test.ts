import { expect, test } from 'vitest';
import { tabOf, withEndings, withKey } from './editText';

test('a key goes in at the cursor, or over what is selected', () => {
  expect(withKey('a list', { start: 0, end: 0 }, '# ')).toBe('# a list');
  expect(withKey('a list', { start: 2, end: 6 }, '*')).toBe('a *');
});

test('Tab types what the file indents with', () => {
  expect(tabOf('all:\n\tmake boat')).toBe('\t');
  expect(tabOf('a:\n  b: 1')).toBe('  ');
});

test('a file of CRLF lines stays one; any other is left as typed', () => {
  expect(withEndings('a\r\nb\r\n', 'a\r\nnew\nb\r\n')).toBe('a\r\nnew\r\nb\r\n');
  expect(withEndings('a\r\nb\n', 'a\r\nc\n')).toBe('a\r\nc\n');
  expect(withEndings('a\n', 'b\n')).toBe('b\n');
});
