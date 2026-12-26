import type { PrDetail } from '@mesa/core';
import { Button } from '@/components/ui/button';
import type { PrReviewState } from '../reading/usePrReview';
import { type Notice, prNotice } from './prNotice';

/** The line over the diff (prNotice), with the way to act on it. */
export function PrNoticeLine(props: {
  pr: PrDetail;
  review: Pick<
    PrReviewState,
    'view' | 'showView' | 'fresh' | 'since' | 'threads' | 'nextAnswer' | 'decide'
  >;
}) {
  const { pr, review } = props;
  const { showView, nextAnswer } = review;
  const notice = prNotice(pr, {
    view: review.view,
    fresh: review.fresh?.size,
    answers: nextAnswer && review.threads.answers,
    since: review.since,
  });
  if (!notice) return null;
  const ways: Partial<Record<Notice['kind'], [label: string, act?: () => void]>> = {
    since: ['Show all changes', showView && (() => showView('all'))],
    answers: [`Next answer, ${nextAnswer?.at} of ${nextAnswer?.of}`, nextAnswer?.go],
    findings: ['Decide', review.decide],
  };
  const [label, act] = ways[notice.kind] ?? [];
  return (
    <div
      data-testid="pr-status"
      className="flex min-h-10 shrink-0 items-center gap-2.5 border-b bg-card px-3 py-1 text-[13px]"
    >
      <notice.icon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      <p className="min-w-0 flex-1 [overflow-wrap:anywhere]">{notice.text}</p>
      {act && (
        <Button size="xs" variant="outline" className="tabular-nums" onClick={act}>
          {label}
        </Button>
      )}
    </div>
  );
}
