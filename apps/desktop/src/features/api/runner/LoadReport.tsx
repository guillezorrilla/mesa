import type { ApiCollection, ApiLoadReport } from '@mesa/core/browser';
import { ErrorLine } from '@/components/status/ErrorLine';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table';

const ms = (value: number | null) => (value === null ? '-' : `${value} ms`);

export function LoadReport({
  load,
  collection,
}: {
  load: ApiLoadReport;
  collection: ApiCollection;
}) {
  const rows = [
    { name: 'All requests', ...load },
    ...load.byRequest.map((r) => ({
      ...r,
      name: collection.requests[r.requestIndex]?.name ?? `Request ${r.requestIndex + 1}`,
    })),
  ];
  return (
    <>
      <p className="text-muted-foreground tabular-nums">
        {load.users} users for {(load.elapsedMs / 1000).toFixed(1)} s, {load.perSecond} requests a
        second
        {load.unfinished > 0 && `, ${load.unfinished} still open at the end`}
      </p>
      {load.broken.map((limit) => (
        <ErrorLine key={limit}>{limit}</ErrorLine>
      ))}
      <Table aria-label="Load results" className="tabular-nums">
        <TableHeader className="bg-panel">
          <TableRow>
            {['Request', 'Sent', 'Failed', 'p50', 'p95', 'p99', 'Slowest'].map((title) => (
              <TableHead key={title}>{title}</TableHead>
            ))}
          </TableRow>
        </TableHeader>
        <TableBody>
          {rows.map((row, i) => (
            // biome-ignore lint/suspicious/noArrayIndexKey: The immutable report can repeat a name.
            <TableRow key={i}>
              <TableCell className="max-w-44 whitespace-normal break-words">{row.name}</TableCell>
              <TableCell>{row.requests}</TableCell>
              <TableCell>{row.failed}</TableCell>
              <TableCell>{ms(row.p50Ms)}</TableCell>
              <TableCell>{ms(row.p95Ms)}</TableCell>
              <TableCell>{ms(row.p99Ms)}</TableCell>
              <TableCell>{ms(row.maxMs)}</TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      {Object.entries(load.failures).map(([reason, count]) => (
        <p key={reason}>
          {count} x {reason}
        </p>
      ))}
    </>
  );
}
