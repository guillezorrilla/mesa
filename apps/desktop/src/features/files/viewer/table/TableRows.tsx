import type { FileTable } from '@mesa/core';
import { type RefObject, useState } from 'react';
import { CenteredState } from '@/components/status/CenteredState';
import type { TableQuery } from '@/lib/client/projects/files';
import { useElementSize } from '@/lib/window/useElementSize';
import type { Place } from '../../tabs/places';
import { useScrollPlace } from '../scrollPlace';
import { type Sort, TableHeadings } from './TableHeadings';
import { TableGap, TablePage } from './TablePage';
import { PAGE, pagesShown, ROW, widthOf } from './tableLayout';

/** A table's rows, those near the screen alone read and drawn. */
export function TableRows(props: {
  table: FileTable;
  query: Omit<TableQuery, 'from' | 'rows'>;
  /** The file's revision: another one is read again. */
  revision?: string;
  sort: Sort | undefined;
  onSort: (sort: Sort | undefined) => void;
  place: RefObject<Place | null>;
}) {
  const { table, query } = props;
  const { columns, matched } = table;
  const { scroller, keep } = useScrollPlace(props.place);
  const { height } = useElementSize(scroller, { width: 0, height: 600 });
  // Down to the page, so a scroll within one draws nothing.
  const [top, setTop] = useState(0);
  const pages = pagesShown(top, height, matched);
  const [first = 1] = pages;
  const drawn = Math.min(matched, first - 1 + pages.length * PAGE);
  return (
    <section
      ref={scroller}
      aria-label={query.path}
      // biome-ignore lint/a11y/noNoninteractiveTabindex: the arrow keys scroll it.
      tabIndex={0}
      className="min-h-0 flex-1 overflow-auto outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:ring-inset"
      onScroll={({ currentTarget }) => {
        keep();
        const page = ROW * PAGE;
        setTop(Math.floor(currentTarget.scrollTop / page) * page);
      }}
    >
      <table
        aria-rowcount={matched + 1}
        className="table-fixed border-collapse text-sm"
        style={{ width: `${columns.reduce((all, column) => all + widthOf(column), 8)}ch` }}
      >
        <colgroup>
          <col style={{ width: '8ch' }} />
          {columns.map((column, index) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: a column is its place.
            <col key={index} style={{ width: `${widthOf(column)}ch` }} />
          ))}
        </colgroup>
        <TableHeadings columns={columns} sort={props.sort} onSort={props.onSort} />
        <TableGap rows={first - 1} />
        {matched > 0 &&
          pages.map((from) => (
            <TablePage
              key={`${from} ${props.revision}`}
              query={{ ...query, from, rows: PAGE }}
              columns={columns}
              count={Math.min(PAGE, matched - from + 1)}
            />
          ))}
        <TableGap rows={matched - drawn} />
      </table>
      {matched === 0 && (
        <CenteredState message={table.total ? 'No row matches.' : 'No rows yet.'} />
      )}
    </section>
  );
}
