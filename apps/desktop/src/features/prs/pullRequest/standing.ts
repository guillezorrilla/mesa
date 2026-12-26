import type { Bucket, PrDetail, PrSince } from '@mesa/core';
import { counted, relativeAgo, type threadProgress } from '@mesa/core/browser';

/** "since your review 2d ago", or just "since your review" when I never left one. */
const sinceReview = (pr: PrDetail, now: number) =>
  `since your review${pr.since.lastWord ? ` ${relativeAgo(pr.since.lastWord, now)}` : ''}`;

/**
 * What the author did since my last review: "Lee pushed 3 commits and replied 2 times". Git's count,
 * once `since` has it, leaves out merges and what a rebase only moved, which the provider's does not.
 */
function news(pr: PrDetail, since?: PrSince | null) {
  const commits = since?.commits ?? pr.since.commits;
  const parts = [
    ...(commits
      ? [`pushed ${counted(commits, 'commit')}`]
      : pr.reviewed?.moved
        ? ['updated the branch']
        : []),
    ...(pr.since.replies ? [`replied ${counted(pr.since.replies, 'time')}`] : []),
  ];
  return parts.length ? `${pr.author} ${parts.join(' and ')}` : 'There is news';
}

/** Why every change shows on a next round, when core could not tell the new ones. */
export function whyAll(since?: PrSince | null) {
  if (since?.gone) return 'The commit you reviewed is gone, so these are all the changes.';
  if (since?.problem)
    return `These are all the changes, as Mesa could not compare: ${since.problem}.`;
  return undefined;
}

/** "1 of your 2 comments resolved", by a re-review's verdicts when it gave some; none without any. */
export function progressWords({ done, of, by }: ReturnType<typeof threadProgress>) {
  if (!of) return undefined;
  return `${done} of your ${counted(of, 'comment')} ${by === 'verdicts' ? 'addressed or partly' : 'resolved'}`;
}

type Say = (pr: PrDetail, now: number, since?: PrSince | null) => string;

const nothingNew = (pr: PrDetail, now: number) => `Nothing new ${sinceReview(pr, now)}.`;

const STANDING: Record<Bucket, Say> = {
  need: (pr) => `${pr.author} asked for your review.`,
  updated: (pr, now, since) => `${news(pr, since)} ${sinceReview(pr, now)}.`,
  waiting: nothingNew,
  done: () => 'Nothing to do: you approved it, or it is merged or closed.',
  other: () => 'Your review is not requested on this PR.',
};

/** Where the pull request stands for me, in one sentence. */
export const standing: Say = (pr, now, since) =>
  pr.mine && pr.state === 'open'
    ? 'This is your own pull request.'
    : STANDING[pr.reviewed?.moved ? 'updated' : pr.bucket](pr, now, since);
