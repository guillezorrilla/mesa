import type { PrDetail } from '@mesa/core';
import { PR_CLIS } from '@mesa/core/browser';
import { Spinner } from '@/components/status/Spinner';
import { Button } from '@/components/ui/button';
import { useSendToBot } from '@/features/bots/send/useSendToBot';
import { noPost } from './noPost';
import { type ReviewRound, ReviewStartButton } from './ReviewStartButton';
import { useStartReview } from './useStartReview';

/** Starts a review, the way the project usually does or as its menu says, and opens its session. */
export function StartReview(props: {
  pr: Pick<PrDetail, 'project' | 'number' | 'provider' | 'url'>;
  round: ReviewRound;
  /** The review session still open on it, opened instead. */
  live?: string;
  agent: string | null | undefined;
  variant: 'default' | 'outline';
  /** Its words alone, where every row has a button. */
  noIcon?: boolean;
}) {
  const { pr, variant } = props;
  const review = useStartReview({ project: pr.project, number: pr.number });
  const send = useSendToBot({ task: pr.url, called: `#${pr.number}` });
  if (review.starting)
    return (
      <Button size="sm" variant={variant} className="min-w-28" disabled>
        <Spinner />
        Starting
      </Button>
    );
  return (
    <>
      <ReviewStartButton
        round={props.round}
        live={props.live}
        usual={review.usual}
        host={PR_CLIS[pr.provider].name}
        noPost={noPost(pr.project, props.agent)}
        onStart={(mode, always) => void review.start(mode, always)}
        onOpen={review.open}
        variant={variant}
        noIcon={props.noIcon}
        more={send?.item}
      />
      {send?.dialog}
    </>
  );
}
