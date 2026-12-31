import type { ReactNode } from 'react';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';
import { shown } from './localServer';

/** The latest calls a local server had, newest first. */
export function CallTable({
  label,
  titles,
  rows,
  empty,
}: {
  label: string;
  titles: [string, string, string];
  rows: [ReactNode, ReactNode, ReactNode][];
  empty: string;
}) {
  if (!rows.length) return <p className="text-muted-foreground">{empty}</p>;
  return (
    <Table aria-label={label} className="tabular-nums">
      <TableHeader className="bg-panel">
        <TableRow>
          {titles.map((title) => (
            <TableHead key={title}>{title}</TableHead>
          ))}
        </TableRow>
      </TableHeader>
      <TableBody>
        {rows
          .slice(-shown)
          .map(([call, status, note], i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: Calls only arrive at the end.
            <TableRow key={i}>
              <TableCell className="whitespace-normal font-mono [overflow-wrap:anywhere]">
                {call}
              </TableCell>
              <TableCell>{status}</TableCell>
              <TableCell className="whitespace-normal [overflow-wrap:anywhere]">{note}</TableCell>
            </TableRow>
          ))
          .reverse()}
      </TableBody>
    </Table>
  );
}
