import type { TableDelimiter } from '@mesa/core';
import { type RefObject, useEffect, useRef, useState } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { useOptional } from '@/lib/calls/useCommand';
import { useDebouncedValue } from '@/lib/time/useDebouncedValue';
import type { Place } from '../../tabs/places';
import { HeaderControls } from '../HeaderControls';
import type { Sort } from './TableHeadings';
import { TableRows } from './TableRows';
import { PAGE } from './tableLayout';

const DELIMITERS: readonly (readonly [TableDelimiter, string])[] = [
  ['comma', 'Comma'],
  ['semicolon', 'Semicolon'],
  ['tab', 'Tab'],
];

/** A CSV or TSV file as a table to sort and filter. It only reads: the file stays as it is. */
export function TableViewer(props: {
  project: string;
  checkout?: string;
  path: string;
  revision?: string;
  /** Has edits that are not on disk, where the rows are read. */
  dirty: boolean;
  place: RefObject<Place | null>;
}) {
  const { project, checkout, path, revision } = props;
  const [typed, setTyped] = useState('');
  const filter = useDebouncedValue(typed.trim(), 200);
  const [picked, setPicked] = useState<TableDelimiter>();
  const [sort, setSort] = useState<Sort>();
  const query = {
    project,
    checkout,
    path,
    delimiter: picked,
    sort: sort?.column,
    descending: sort?.descending,
    filter,
  };
  const { data, error, refresh } = useOptional('files.table', { ...query, from: 1, rows: PAGE });
  // The file changed on disk: its columns and its length may have too.
  const read = useRef(revision);
  useEffect(() => {
    if (read.current === revision) return;
    read.current = revision;
    void refresh();
  }, [revision, refresh]);
  // While another order or filter is read, the rows of the last one stay.
  const [last, setLast] = useState(data);
  if (data && data !== last) setLast(data);
  const table = data ?? last;
  return (
    <>
      <HeaderControls>
        <Input
          type="search"
          size="sm"
          aria-label="Filter rows"
          placeholder="Filter rows"
          className="mr-1 h-7 w-24 @2xl:w-40"
          value={typed}
          onChange={({ target }) => setTyped(target.value)}
        />
        <span className="w-28 shrink-0">
          <NativeSelect
            size="sm"
            aria-label="Delimiter"
            className="data-[size=sm]:h-7"
            value={picked ?? table?.delimiter ?? 'comma'}
            onChange={({ target }) => {
              setPicked(target.value as TableDelimiter);
              // Its columns are others.
              setSort(undefined);
            }}
          >
            {DELIMITERS.map(([value, name]) => (
              <NativeSelectOption key={value} value={value}>
                {name}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </span>
      </HeaderControls>
      {props.dirty && (
        <p role="status" className="shrink-0 border-b px-3 py-1.5 text-muted-foreground text-xs">
          Your edits are not saved: the table shows the file as it is on disk.
        </p>
      )}
      {table ? (
        <TableRows
          table={table}
          query={query}
          revision={revision}
          sort={sort}
          onSort={setSort}
          place={props.place}
        />
      ) : (
        <CenteredState alert={Boolean(error)} message={error?.message ?? 'Reading the table...'} />
      )}
    </>
  );
}
