// @vitest-environment happy-dom

import { act } from 'react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import type { FileTarget } from '@/features/files/tabs/tab';
import {
  click,
  deferred,
  failure,
  fakeBridge,
  fill,
  press,
  renderWithMesa,
  textFound,
} from '@/lib/testing';
import { FileSearch } from './FileSearch';
import type { FileAsked } from './useFileSearch';

beforeEach(() => vi.useFakeTimers({ shouldAdvanceTime: true }));
afterEach(() => vi.useRealTimers());

const opened: FileTarget[] = [];
const search = (props: { asked?: FileAsked } = {}) => (
  <FileSearch
    project="lantern-cove"
    fontSize={18}
    onOpen={(target) => opened.push(target)}
    {...props}
  />
);
const labelled = (label: string) =>
  document.querySelector<HTMLElement>(`[aria-label="${label}"]`) ?? undefined;
const type = (label: string, text: string) => fill(labelled(label) as HTMLInputElement, text);
const settle = () => act(async () => void (await vi.advanceTimersByTimeAsync(260)));
const rows = () => [
  ...(labelled('File search results')?.querySelectorAll<HTMLElement>('[data-file-row]') ?? []),
];
const hit = {
  line: 7,
  column: 9,
  length: 4,
  text: '  const tide = 2;',
  ranges: [[8, 12]],
} as never;

test('what is typed is searched for once it stops, with its flags and scope, and a hit opens selected', async () => {
  const { bridge, calls } = fakeBridge({ 'files search': () => textFound('src/tide.ts', hit) });
  await renderWithMesa(search(), bridge);
  await type('Search in files', 'ti');
  await type('Search in files', 'tide');
  await click(labelled('Match case'));
  await type('Folders to search in', 'src, !*.test.ts');
  expect(calls.filter((args) => args[2] === 'search')).toHaveLength(0);
  await settle();
  const asked = calls.filter((args) => args[2] === 'search');
  expect(asked).toHaveLength(1);
  expect(asked[0]).toEqual(expect.arrayContaining(['--case', '--in=src', '--not=*.test.ts']));
  expect(asked[0]?.slice(-3)).toEqual(['--', 'lantern-cove', 'tide']);
  expect(document.querySelector('[role=status]')?.textContent).toBe('1 line in 1 file');
  expect(rows().map((row) => row.textContent)).toEqual(['tide.tssrc1', '7const tide = 2;']);
  expect(rows()[1]?.querySelector('mark')?.textContent).toBe('tide');
  expect(getComputedStyle(labelled('File search results') as HTMLElement).fontSize).toBe('18px');
  await click(rows()[1]);
  expect(opened).toEqual([{ path: 'src/tide.ts', line: 7, column: 9, length: 4 }]);
  await click(rows()[0]);
  expect(rows()).toHaveLength(1);
});

test('an older search that answers late is dropped', async () => {
  const slow = deferred();
  const { bridge } = fakeBridge({
    'files search': (args) => (args.at(-1) === 'old' ? slow.promise : textFound('new.ts', hit)),
  });
  await renderWithMesa(search(), bridge);
  await type('Search in files', 'old');
  await settle();
  await type('Search in files', 'new');
  await settle();
  await act(async () => slow.resolve(textFound('old.ts', hit)));
  expect(rows()[0]?.textContent).toContain('new.ts');
});

test('a wrong expression says so under the field, and no results names the scope', async () => {
  const { bridge } = fakeBridge({
    'files search': (args) =>
      args.includes('--regex')
        ? failure('invalid regular expression: parentheses not balanced', 'usage')
        : textFound('none.ts'),
  });
  const byTestId = await renderWithMesa(search({ asked: { query: 'a(', folder: 'docs' } }), bridge);
  expect(document.activeElement).toBe(labelled('Search in files'));
  await settle();
  expect(document.body.textContent).toContain('Nothing found in docs.');
  await click(labelled('Regular expression'));
  await settle();
  expect(document.querySelector('[role=alert]')?.textContent).toContain('not balanced');
  expect(byTestId('toast')).toHaveLength(0);
  await press(labelled('Search in files') ?? null, 'Enter');
});
