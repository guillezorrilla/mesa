import { expect, test } from 'vitest';
import { fileOfHref } from './fileHref';

test('a link names a file from the folder of its text, and never one outside the checkout', () => {
  const from = 'docs/adr/0001.md';
  expect(fileOfHref('0002.md#why', from)).toBe('docs/adr/0002.md');
  expect(fileOfHref('../img/a%20b.png?raw=1', from)).toBe('docs/img/a b.png');
  expect(fileOfHref('/README.md', from)).toBe('README.md');
  for (const none of [
    '#why',
    'https://tide.test/a.md',
    '//tide.test/a',
    'mailto:a@tide.test',
    '../../../etc/hosts',
    '',
  ])
    expect(fileOfHref(none, from)).toBeUndefined();
});
