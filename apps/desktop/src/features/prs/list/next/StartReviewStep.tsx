import type { PrRow } from '@mesa/core';
import { PR_CLIS } from '@mesa/core/browser';
import { Loader2 } from 'lucide-react';
import { useEffect, useEffectEvent } from 'react';
import { useToast } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { useNavigate } from '@/lib/window/useNavigate';
import { noPost } from '../../pullRequest/noPost';
import { ReviewStartButton } from '../../pullRequest/ReviewStartButton';
import { useStartReview } from '../../pullRequest/useStartReview';

/** Starts a review from its row, the way the project usually does or as its menu says, and opens it. */
export function StartReviewStep(props: {
  pr: PrRow;
  /** The review session still open on it, opened instead. */
  live?: string;
  agent: string | null | undefined;
  variant: 'default' | 'outline';
}) {
  const { pr, variant } = props;
  const navigate = useNavigate();
  const toast = useToast();
  const review = useStartReview({ project: pr.project, number: pr.number });
  const open = (id: string) => navigate?.({ kind: 'session', id });
  const { session } = review;
  // Only while the row still shows: a person who went elsewhere meanwhile stays there.
  const started = useEffectEvent((id: string) => {
    if (review.note) toast(review.note);
    open(id);
  });
  useEffect(() => {
    if (session) started(session);
  }, [session]);
  if (review.steps?.some((step) => step.state === 'now'))
    return (
      <Button size="sm" variant={variant} className="min-w-28" disabled>
        <Loader2 aria-hidden className="animate-spin motion-reduce:animate-none" />
        Starting
      </Button>
    );
  return (
    <ReviewStartButton
      round="first"
      live={props.live}
      usual={review.usual}
      host={PR_CLIS[pr.provider].name}
      noPost={noPost(pr.project, props.agent)}
      onStart={(mode, always) =>
        void review.start(mode, always, 'Read the PR and check out its head')
      }
      onOpen={open}
      variant={variant}
      noIcon
    />
  );
}
