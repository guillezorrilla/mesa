import type { ApiEvent } from '@mesa/core/browser';
import { Download } from 'lucide-react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';
import { useSaveText } from '@/lib/calls/useSaveText';

const shown = (value: unknown) =>
  value === null ? 'NULL' : typeof value === 'string' ? value : JSON.stringify(value);

/** The rows of one statement, as the source sent them. */
export function RowsTable({ event }: { event: Extract<ApiEvent, { type: 'rows' }> }) {
  const count = event.rows.length;
  const save = useSaveText();
  return (
    <>
      <Muted>
        {event.changed === null
          ? `${count} ${count === 1 ? 'row' : 'rows'}${event.truncated ? ', and more were left out' : ''}`
          : `${event.changed} ${event.changed === 1 ? 'row' : 'rows'} changed`}
      </Muted>
      {count > 0 && (
        <Button
          type="button"
          size="sm"
          variant="outline"
          className="justify-self-start"
          title="Use the file as the dataset of a collection run"
          onClick={() => void save('rows.json', JSON.stringify(event))}
        >
          <Download aria-hidden />
          Save rows
        </Button>
      )}
      {event.columns.length > 0 && (
        <Table>
          <TableHeader>
            <TableRow>
              {event.columns.map((column, i) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: two columns may share a name.
                <TableHead key={i}>{column}</TableHead>
              ))}
            </TableRow>
          </TableHeader>
          <TableBody>
            {event.rows.map((row, i) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: rows have no identity and never move.
              <TableRow key={i}>
                {row.map((value, j) => (
                  <TableCell
                    // biome-ignore lint/suspicious/noArrayIndexKey: a cell is its place.
                    key={j}
                    className={value === null ? 'text-muted-foreground' : 'font-mono'}
                  >
                    {shown(value)}
                  </TableCell>
                ))}
              </TableRow>
            ))}
          </TableBody>
        </Table>
      )}
    </>
  );
}
