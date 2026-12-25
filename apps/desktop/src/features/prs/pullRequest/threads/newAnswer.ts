import type { PrDetail } from '@mesa/core';
import type { Thread } from './threadPlace';

/** Whether `comment` answers me in a thread of mine since my last word on the pull request. */
export const isNewAnswer = (
  { since }: Pick<PrDetail, 'since'>,
  thread: Thread,
  comment: Thread['comments'][number],
) =>
  thread.answered &&
  !comment.mine &&
  (!since.lastWord || Date.parse(comment.at) > Date.parse(since.lastWord));
