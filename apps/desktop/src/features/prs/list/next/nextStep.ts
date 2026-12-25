import type { PrRow } from '@mesa/core';
import type { RowReview } from '../../reviewSessions';

/**
 * The steps that are done on the pull request's own screen, with their button's words. All of them
 * open it as it opens by itself; a step that should land on a part of it is told apart here.
 */
export const ON_THE_PR = {
  answers: 'Read the answers',
  changed: 'See what changed',
  decide: 'Decide',
  finish: 'Finish review',
  open: 'Open',
} as const;

/** The one thing to do next with a pull request; `start` and `merge` are done from the list. */
type NextStep = keyof typeof ON_THE_PR | 'start' | 'merge';

/** The next step of `pr`, from whose turn core says it is and why. */
export function nextStep(pr: PrRow, review?: RowReview): NextStep {
  // Mesa merges through gh, so a pull request on Bitbucket is only opened.
  if (pr.turn === 'ready') return pr.provider === 'github' ? 'merge' : 'open';
  if (pr.turn !== 'you' || review?.running) return 'open';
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
