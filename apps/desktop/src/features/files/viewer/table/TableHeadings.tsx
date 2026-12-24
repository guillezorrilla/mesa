import type { FileTable } from '@mesa/core';
import { ArrowDown, ArrowUp } from 'lucide-react';
import { TableHead, TableHeader } from '@/components/ui/table';

export type Sort = { column: number; descending: boolean };
/** What a press on a heading asks for: up, then down, then the file's own order. */
const next = (column: number, sort: Sort | undefined): Sort | undefined => {
  if (sort?.column !== column) return { column, descending: false };
  return sort.descending ? undefined : { column, descending: true };
};

/** The columns' names, each a button that sorts by it. */
export function TableHeadings(props: {
  columns: FileTable['columns'];
  sort: Sort | undefined;
  onSort: (sort: Sort | undefined) => void;
}) {
  const { columns, sort, onSort } = props;
  return (
    <TableHeader className="sticky top-0 z-10 bg-card shadow-[0_1px_0_var(--border)]">
      <tr>
        <TableHead className="h-8" aria-label="Row" />
        {columns.map(({ name, numeric }, index) => {
          const column = index + 1;
          const by = sort?.column === column ? sort : undefined;
          const Arrow = by?.descending ? ArrowDown : ArrowUp;
          return (
            <TableHead
              key={column}
              aria-sort={by ? (by.descending ? 'descending' : 'ascending') : 'none'}
              className="h-8 p-0 text-xs"
            >
              <button
                type="button"
                title={name}
                className={`flex h-8 w-full items-center gap-1 px-2 outline-none hover:bg-accent focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:ring-inset ${numeric ? 'justify-end' : ''}`}
                onClick={() => onSort(next(column, sort))}
              >
                <span className="truncate">{name || `Column ${column}`}</span>
                {by && <Arrow aria-hidden className="size-3.5 shrink-0" />}
              </button>
            </TableHead>
          );
        })}
      </tr>
    </TableHeader>
  );
}
