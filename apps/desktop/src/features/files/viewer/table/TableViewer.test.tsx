// @vitest-environment happy-dom
import type { FileTable } from '@mesa/core';
import { act, useState } from 'react';
import { expect, test, vi } from 'vitest';
import { click, envelope, fakeBridge, fill, renderWithMesa } from '@/lib/testing';
import { TableViewer } from './TableViewer';
import { PAGE, pagesShown, ROW } from './tableLayout';

const table: FileTable = {
  checkout: { project: 'lantern-cove', path: '/src/lantern-cove', registered: true },
  path: 'berths.csv',
  delimiter: 'semicolon',
  columns: [
    { name: 'berth', width: 5, numeric: false },
    { name: 'depth', width: 5, numeric: true },
  ],
  total: 2,
  matched: 2,
  from: 1,
  rows: [
    { number: 1, cells: ['North', '4.5'] },
    { number: 2, cells: ['South', '2'] },
  ],
};

test('sorts, filters and splits by asking for the rows again, and never writes the file', async () => {
  const { bridge, calls } = fakeBridge({ 'files table': () => envelope(table) });
  await renderWithMesa(
    <TableViewer
      project="lantern-cove"
      path="berths.csv"
      dirty={false}
      place={{ current: null }}
    />,
    bridge,
  );
  const heading = () => document.querySelectorAll('th')[2];
  const last = () => calls.at(-1)?.slice(3).join(' ');
  const select = () => document.querySelector<HTMLSelectElement>('select[aria-label=Delimiter]');
  expect(document.querySelectorAll('tbody tr')[0]?.textContent).toBe('1North4.5');
  expect(select()?.value).toBe('semicolon');
  await click(heading()?.querySelector('button') ?? undefined);
  expect(heading()?.getAttribute('aria-sort')).toBe('ascending');
  expect(last()).toContain('--sort 2');
  await click(heading()?.querySelector('button') ?? undefined);
  expect(heading()?.getAttribute('aria-sort')).toBe('descending');
  expect(last()).toContain('--sort 2 --descending');
  await click(heading()?.querySelector('button') ?? undefined);
  expect(heading()?.getAttribute('aria-sort')).toBe('none');
  await fill(document.querySelector<HTMLInputElement>('[aria-label="Filter rows"]'), '--nor');
  await vi.waitFor(() => expect(last()).toContain('--filter=--nor'));
  await act(async () => {
    const field = select();
    if (field) field.value = 'tab';
    field?.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await vi.waitFor(() => expect(last()).toContain('--delimiter tab'));
  expect(new Set(calls.map((call) => call.slice(1, 3).join(' ')))).toEqual(
    new Set(['files table']),
  );
});

test('a file that grew on disk shows its new rows and columns', async () => {
  let now = table;
  const { bridge } = fakeBridge({ 'files table': () => envelope(now) });
  const view = (revision: string) => (
    <TableViewer
      project="lantern-cove"
      path="berths.csv"
      revision={revision}
      dirty={false}
      place={{ current: null }}
    />
  );
  let next: () => void = () => undefined;
  function Changing() {
    const [revision, setRevision] = useState('1');
    next = () => setRevision('2');
    return view(revision);
  }
  await renderWithMesa(<Changing />, bridge);
  now = {
    ...table,
    columns: [...table.columns, { name: 'lamp', width: 5, numeric: false }],
    total: 250,
    matched: 250,
  };
  await act(async () => next());
  await vi.waitFor(() => expect(document.querySelectorAll('th')).toHaveLength(4));
  expect(document.querySelector('table')?.getAttribute('aria-rowcount')).toBe('251');
});

test('of a long table only the rows near the screen are asked for', () => {
  expect(pagesShown(0, 600, 1_000_000)).toEqual([1, PAGE + 1]);
  expect(pagesShown(ROW * PAGE * 50, 600, 1_000_000)).toEqual([4901, 5001, 5101]);
  expect(pagesShown(ROW * PAGE * 50, 600, 120)).toEqual([101]);
  expect(pagesShown(0, 600, 0)).toEqual([1]);
});
