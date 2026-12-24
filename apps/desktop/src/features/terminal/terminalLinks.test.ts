import { expect, it } from 'vitest';
import { terminalLinks } from './terminalLinks';

it('finds web addresses without the punctuation after them, and files with a line', () => {
  expect(terminalLinks('See https://example.com/a?b=1). Then src/app.ts:12:3, ok')).toEqual([
    { kind: 'web', target: 'https://example.com/a?b=1', at: 4 },
    { kind: 'file', target: 'src/app.ts:12:3', at: 37 },
  ]);
});

it('leaves a file inside a web address, and one with no line, alone', () => {
  expect(terminalLinks("https://example.com/x('a.ts:3 and src/app.ts")).toEqual([
    { kind: 'web', target: 'https://example.com/x(', at: 0 },
    { kind: 'file', target: 'a.ts:3', at: 23 },
  ]);
});
