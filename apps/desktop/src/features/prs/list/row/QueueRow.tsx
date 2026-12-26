import type { PrRow } from '@mesa/core';
import type { ReactNode } from 'react';
import { AgoTime } from '@/components/figures/AgoTime';
import { TableCell, TableRow } from '@/components/ui/table';
import { cn } from '@/lib/utils';
import { ChecksFact } from '../../checks/ChecksFact';
import type { RowReview } from '../../reviewSessions';
import { ChangesFact } from './ChangesFact';
import { CommentsFact } from './CommentsFact';
import { NARROW } from './narrow';
import { ReviewersFact } from './ReviewersFact';
import { RowSubject } from './RowSubject';

/** One pull request of the queue: what it is and why it is there, its facts, and its next step. */
export function QueueRow(props: {
  pr: PrRow;
  review?: RowReview;
  /** The session behind it. */
  session: ReactNode;
  onOpen: () => void;
  onChecks: () => void;
  /** Its one button. */
  children: ReactNode;
}) {
  const { pr } = props;
  return (
    <TableRow data-testid="queue-row" className={cn('focus-within:bg-muted/50', NARROW.row)}>
      <TableCell className={cn('pl-1', NARROW.subject)}>
        <RowSubject pr={pr} review={props.review} onOpen={props.onOpen} />
      </TableCell>
      <TableCell className={cn('text-[13px]', NARROW.fact, NARROW.firstFact)}>
        {props.session}
      </TableCell>
      <TableCell className={cn('whitespace-normal text-[13px]', NARROW.fact)}>
        <CommentsFact threads={pr.threads} />
      </TableCell>
      <TableCell className={cn('text-[13px]', NARROW.fact)}>
        <ChecksFact checks={pr.checks} onOpen={props.onChecks} />
      </TableCell>
      <TableCell className={cn('text-[13px]', NARROW.fact)}>
        <ReviewersFact pr={pr} />
      </TableCell>
      <TableCell className={NARROW.fact}>
        <ChangesFact pr={pr} />
      </TableCell>
      <TableCell className={NARROW.fact}>
        <AgoTime at={pr.updatedAt} />
      </TableCell>
      <TableCell className={NARROW.step}>
        <div className="flex justify-end">{props.children}</div>
      </TableCell>
    </TableRow>
  );
}
