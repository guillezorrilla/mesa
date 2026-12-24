import { expect, it } from 'vitest';
import { terminalLinks } from './terminalLinks';

const targets = (line: string) => terminalLinks(line).map(({ target }) => target);

it('finds web addresses without the punctuation after them, and files with a line', () => {
  expect(terminalLinks('See https://example.com/a?b=1). Then src/app.ts:12:3, ok')).toEqual([
    { kind: 'web', target: 'https://example.com/a?b=1', at: 4 },
    { kind: 'file', target: 'src/app.ts:12:3', at: 37 },
  ]);
});

it('finds a file with no line, relative or absolute, as programs print them', () => {
  expect(targets('Read(src/app.ts) then docs/Makefile.')).toEqual(['src/app.ts', 'docs/Makefile']);
  expect(targets('/tmp/reef/tide.md and "tide.md"')).toEqual(['/tmp/reef/tide.md', 'tide.md']);
  expect(targets('src/app.ts:12:const tide = 2;')).toEqual(['src/app.ts:12']);
  expect(targets('./app/[id]/page.tsx:4 app/(tabs)/index.tsx --file=.gitignore a/añb.ts')).toEqual([
    './app/[id]/page.tsx:4',
    'app/(tabs)/index.tsx',
    '.gitignore',
    'a/añb.ts',
  ]);
  expect(targets('no path here, only words')).toEqual([]);
});

it('leaves a file inside a web address alone', () => {
  expect(terminalLinks('https://example.com/x(a.ts:3 and so on')).toEqual([
    { kind: 'web', target: 'https://example.com/x(a.ts:3', at: 0 },
  ]);
});
