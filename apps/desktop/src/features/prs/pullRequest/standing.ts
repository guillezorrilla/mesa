import type { Bucket, PrDetail } from '@mesa/core';
import { counted, relativeAgo } from '@mesa/core/browser';

/** "since your review 2d ago", or just "since your review" when I never left one. */
const sinceReview = (pr: PrDetail, now: number) =>
  `since your review${pr.since.lastWord ? ` ${relativeAgo(pr.since.lastWord, now)}` : ''}`;

/** What the author did since my last review: "Lee pushed 3 commits and replied 2 times". */
function news(pr: PrDetail) {
  const parts = [
    ...(pr.since.commits ? [`pushed ${counted(pr.since.commits, 'commit')}`] : []),
    ...(pr.since.replies ? [`replied ${counted(pr.since.replies, 'time')}`] : []),
  ];
  return parts.length ? `${pr.author} ${parts.join(' and ')}` : 'There is news';
}

export const nothingNew = (pr: PrDetail, now: number) => `Nothing new ${sinceReview(pr, now)}.`;

const STANDING: Record<Bucket, (pr: PrDetail, now: number) => string> = {
  need: (pr) => `${pr.author} asked for your review.`,
  updated: (pr, now) => `${news(pr)} ${sinceReview(pr, now)}.`,
  waiting: nothingNew,
  done: () => 'Nothing to do: you approved it, or it is merged or closed.',
  other: () => 'Your review is not requested on this PR.',
};

/** Where the pull request stands for me, in one sentence. */
export const standing = (pr: PrDetail, now: number) => STANDING[pr.bucket](pr, now);
