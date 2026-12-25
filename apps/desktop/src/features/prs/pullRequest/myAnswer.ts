import type { PrDetail } from '@mesa/core';

type Answered = Pick<PrDetail, 'verdict' | 'bucket' | 'reviewed' | 'since'>;

/** My last answer; none when I gave none. On GitHub a comment alone is no review, so it has no verdict. */
export const myAnswer = ({ verdict, bucket, reviewed, since }: Answered) =>
  verdict ?? (bucket === 'waiting' || (reviewed && since.lastWord) ? 'commented' : undefined);

/** Whether that answer still stands: the author did nothing after it, so no new one is due. */
export const answerStands = (pr: Answered) =>
  myAnswer(pr) !== undefined && pr.bucket !== 'updated' && !pr.reviewed?.moved;
