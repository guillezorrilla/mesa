import type { PrRow } from '@mesa/core';
import type { RowReview } from '../../reviewSessions';

/**
 * The steps that are done on the pull request's own screen, with their button's words. The button
 * passes its step to the screen's `onOpen` (ReviewsScreen), which says where on it that lands.
 */
export const ON_THE_PR = {
  answers: 'Read the answers',
  changed: 'See what changed',
  decide: 'Decide',
  finish: 'Finish review',
  open: 'Open',
} as const;

export type PrStep = keyof typeof ON_THE_PR;

/** The one thing to do next with a pull request; `start` and `merge` are done from the list. */
type NextStep = PrStep | 'start' | 'merge';

/** The next step of `pr`, from whose turn core says it is and why. */
export function nextStep(pr: PrRow, review?: RowReview): NextStep {
  if (review?.running) return 'open';
  // Mesa merges through gh, so a pull request on Bitbucket is only opened.
  if (pr.turn === 'ready') return pr.provider === 'github' ? 'merge' : 'open';
  if (pr.turn !== 'you') return 'open';
  switch (pr.reason) {
    case 'replies':
      return 'answers';
    case 'updated':
      return 'changed';
    case 'unsent':
      return review?.drafts ? 'decide' : 'finish';
    case 'asked':
      return 'start';
    default:
      return 'open';
  }
}
