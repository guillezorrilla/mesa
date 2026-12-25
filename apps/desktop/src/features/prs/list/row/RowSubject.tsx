import type { PrRow } from '@mesa/core';
import { PersonAvatar } from '@/components/figures/PersonAvatar';
import { cn } from '@/lib/utils';
import type { RowReview } from '../../reviewSessions';
import { ROW_OPENER } from '../useQueueKeys';
import { PrBadges } from './PrBadges';
import { reasonWords } from './reasonWords';

/** Which pull request a row is and why it is there: its author, title, place and reason. Opens it. */
export function RowSubject(props: { pr: PrRow; review?: RowReview; onOpen: () => void }) {
  const { pr } = props;
  const reason = reasonWords(pr, props.review);
  return (
    <button
      type="button"
      data-testid="pr-row"
      {...ROW_OPENER}
      className="flex w-full min-w-0 items-center gap-3 rounded-md p-1 text-left outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
      onClick={props.onOpen}
    >
      <PersonAvatar name={pr.author} className="size-8 text-xs" />
      <span className="min-w-0 flex-1">
        <span className="flex min-w-0 items-center gap-2">
          <span title={pr.title} className="min-w-0 truncate font-medium text-sm">
            {pr.title}
          </span>
          <span className="flex max-w-1/2 shrink-0 gap-1 text-muted-foreground text-xs tabular-nums">
            <span className="truncate">{pr.project}</span> #{pr.number}
          </span>
          <PrBadges pr={pr} />
        </span>
        <span className={cn('mt-0.5 flex min-w-0 items-center gap-1.5 text-[13px]', reason.tone)}>
          <reason.icon aria-hidden className="size-3.5 shrink-0" />
          <span title={reason.text} data-testid="pr-reason" className="truncate">
            {reason.text}
          </span>
        </span>
      </span>
    </button>
  );
}
