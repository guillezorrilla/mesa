import { expect, test } from 'vitest';
import { changedWords } from './changedWords';

const marked = (left: string, right: string) => {
  const words = changedWords(left, right);
  const cut = (text: string, spans: readonly (readonly [number, number])[]) =>
    spans.map(([from, to]) => text.slice(from, to));
  return [cut(left, words.left), cut(right, words.right)];
};

test('the words that changed inside a line are marked on each side', () => {
  expect(marked('const tide = low(3);', 'const tide = high(3, 4);')).toEqual([
    ['low'],
    ['high', ', 4'],
  ]);
  expect(marked('  return x;', '\treturn x;')).toEqual([['  '], ['\t']]);
});

test('lines with little in common, and equal ones, have no marks', () => {
  expect(marked('import a from "b";', 'export type Harbour = number;')).toEqual([[], []]);
  expect(marked('same', 'same')).toEqual([[], []]);
});
