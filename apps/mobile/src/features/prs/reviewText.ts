import { BUCKET_LABELS, type PhonePrDetail, REVIEW_WAYS } from '@mesa/core/phone';

/** The ways to start a review, in the desktop's words: a sheet's buttons have no room to explain. */
export function startAsk() {
  const modes = ['drafts', 'post'] as const;
  const ways = modes.map((mode) => REVIEW_WAYS[mode]);
  return {
    modes,
    titles: ways.map(({ title }) => title),
    message: ways.map(({ title, text }) => `${title}: ${text('the pull request')}`).join('\n\n'),
  };
}

/** The review's sentence and its one action: open the live review session, else start one. */
export function reviewText(pr: Pick<PhonePrDetail, 'bucket' | 'drafts' | 'review'>) {
  const drafts = pr.drafts.length;
  const waiting = drafts
    ? ` ${drafts} draft ${drafts === 1 ? 'comment waits' : 'comments wait'} for you to submit.`
    : '';
  if (pr.review)
    return {
      say: `A review session is ${pr.review.working ? 'at work' : 'open and idle'}, ${pr.review.mode === 'post' ? 'posting its comments' : 'leaving drafts'}.${waiting}`,
      action: 'Open the review session',
    };
  const bucket =
    pr.bucket === 'done'
      ? 'Nothing to do: you approved it, or it is merged or closed'
      : (BUCKET_LABELS[pr.bucket as keyof typeof BUCKET_LABELS] ?? 'Not for you');
  return {
    say: `${bucket}.${waiting}`,
    action: pr.bucket === 'updated' || pr.bucket === 'waiting' ? 'Re-review...' : 'Start review...',
  };
}
