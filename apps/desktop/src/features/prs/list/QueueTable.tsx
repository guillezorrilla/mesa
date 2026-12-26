import type { ReactNode } from 'react';
import { Table, TableBody, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { cn } from '@/lib/utils';
import type { QueueGroup } from './queueGroups';
import { NARROW } from './row/narrow';

/** The columns; the facts' are wider in a wide list, and the first takes what is left. */
const COLUMNS: { name: string; className?: string }[] = [
  { name: 'Pull request', className: '@max-[77rem]:sr-only' },
  { name: 'Session', className: cn('w-36 @[100rem]:w-48', NARROW.firstFact) },
  { name: 'Comments', className: 'w-36 @[100rem]:w-48' },
  { name: 'Checks', className: 'w-32 @[100rem]:w-48' },
  { name: 'Other reviewers', className: 'w-32 @[100rem]:w-48' },
  { name: 'Changes', className: 'w-28 @[100rem]:w-40' },
  { name: 'Updated', className: 'w-20 @[100rem]:w-32' },
];

/** The queue as one table, a body per group under its title and count; `children` draws its rows. */
export function QueueTable(props: {
  groups: readonly QueueGroup[];
  children: (group: QueueGroup) => ReactNode;
}) {
  return (
    <Table className="table-fixed @max-[77rem]:block">
      <TableHeader className="@max-[77rem]:block">
        <TableRow className={cn('hover:bg-transparent', NARROW.row)}>
          {COLUMNS.map(({ name, className }) => (
            <TableHead
              key={name}
              scope="col"
              className={cn(
                'h-9 font-normal text-muted-foreground text-xs @max-[77rem]:w-auto @max-[77rem]:content-center',
                className,
              )}
            >
              {name}
            </TableHead>
          ))}
          <TableHead scope="col" className="w-44 @max-[77rem]:sr-only">
            <span className="sr-only">Next step</span>
          </TableHead>
        </TableRow>
      </TableHeader>
      {props.groups.map((group) => (
        <TableBody key={group.turn} data-testid="queue-group" className="@max-[77rem]:block">
          <TableRow className="border-0 hover:bg-transparent @max-[77rem]:block">
            <TableHead
              colSpan={COLUMNS.length + 1}
              scope="rowgroup"
              className="h-auto pt-6 pb-2 font-semibold text-[13px] @max-[77rem]:block"
            >
              {group.title}
              <span className="ml-2 font-normal text-muted-foreground tabular-nums">
                {group.prs.length}
              </span>
            </TableHead>
          </TableRow>
          {props.children(group)}
        </TableBody>
      ))}
    </Table>
  );
}
