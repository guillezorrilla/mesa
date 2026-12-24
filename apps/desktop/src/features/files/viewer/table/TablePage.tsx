import type { FileTable } from '@mesa/core';
import { TableBody, TableCell, TableRow } from '@/components/ui/table';
import { useOptional } from '@/lib/calls/useCommand';
import type { TableQuery } from '@/lib/client/projects/files';
import { ROW } from './tableLayout';

/** One read of a table's rows, its place held empty until they are there. */
export function TablePage(props: {
  query: TableQuery;
  columns: FileTable['columns'];
  /** How many rows it will have. */
  count: number;
}) {
  const { data } = useOptional('files.table', props.query);
  if (!data) return <TableGap rows={props.count} />;
  return (
    <TableBody>
      {data.rows.map(({ number, cells }) => (
        <TableRow key={number} style={{ height: ROW }}>
          <TableCell className="px-2 py-0 text-right text-muted-foreground text-xs tabular-nums">
            {number}
          </TableCell>
          {props.columns.map(({ numeric, width }, index) => (
            <TableCell
              // biome-ignore lint/suspicious/noArrayIndexKey: a cell is its column.
              key={index}
              title={width > 48 ? cells[index] : undefined}
              className={`truncate px-2 py-0 text-[13px] ${numeric ? 'text-right tabular-nums' : ''}`}
            >
              {cells[index]}
            </TableCell>
          ))}
        </TableRow>
      ))}
    </TableBody>
  );
}

/** The space of rows that are not drawn. */
export const TableGap = ({ rows }: { rows: number }) =>
  rows > 0 && (
    <tbody aria-hidden>
      <tr style={{ height: rows * ROW }} />
    </tbody>
  );
