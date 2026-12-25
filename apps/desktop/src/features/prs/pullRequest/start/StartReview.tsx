import type { PrDetail } from '@mesa/core';
import { PR_CLIS } from '@mesa/core/browser';
import { Loader2 } from 'lucide-react';
import { useEffect, useEffectEvent } from 'react';
import { useToast } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { useNavigate } from '@/lib/window/useNavigate';
import { noPost } from './noPost';
import { ReviewStartButton } from './ReviewStartButton';
import { useStartReview } from './useStartReview';

/** Starts a review, the way the project usually does or as its menu says, and opens its session. */
export function StartReview(props: {
  pr: Pick<PrDetail, 'project' | 'number' | 'provider'>;
  /** My first review of it, or a next one. */
  round: 'first' | 'next';
  /** The review session still open on it, opened instead. */
  live?: string;
  agent: string | null | undefined;
  variant: 'default' | 'outline';
  /** Its words alone, where every row has a button. */
  noIcon?: boolean;
}) {
  const { pr, variant } = props;
  const navigate = useNavigate();
  const toast = useToast();
  const review = useStartReview({ project: pr.project, number: pr.number });
  const open = (id: string) => navigate?.({ kind: 'session', id });
  const { session } = review;
  // Only while it still shows: a person who went elsewhere meanwhile stays there.
  const started = useEffectEvent((id: string) => {
    if (review.note) toast(review.note);
    open(id);
  });
  useEffect(() => {
    if (session) started(session);
  }, [session]);
  if (review.starting)
    return (
      <Button size="sm" variant={variant} className="min-w-28" disabled>
        <Loader2 aria-hidden className="animate-spin motion-reduce:animate-none" />
        Starting
      </Button>
    );
  return (
    <ReviewStartButton
      round={props.round}
      live={props.live}
      usual={review.usual}
      host={PR_CLIS[pr.provider].name}
      noPost={noPost(pr.project, props.agent)}
      onStart={(mode, always) => void review.start(mode, always)}
      onOpen={open}
      variant={variant}
      noIcon={props.noIcon}
    />
  );
}
