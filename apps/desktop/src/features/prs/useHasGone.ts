import { useState } from 'react';
import type { ReviewsView } from '@/lib/window/workspaceView';
import { prKey } from './prKey';
import type { Prs } from './usePrs';

/**
 * Whether the pull request Reviews was left on has gone from `prs`. One that never was there, of a
 * project's Everyone tab, has not, nor has one of a project that could not be read this time.
 */
export function useHasGone(reviews: ReviewsView | undefined, prs: Prs | undefined) {
  const [listed, setListed] = useState<string>();
  const list = prs?.list.data;
  if (reviews?.kind !== 'pr' || !list) return false;
  const key = prKey(reviews);
  const isListed = list.prs.some((pr) => prKey(pr) === key);
  if (isListed && listed !== key) setListed(key);
  const unread = [...list.problems, ...list.blocked, ...(list.missing ?? [])].some(
    ({ project }) => project === reviews.project,
  );
  return !isListed && !unread && listed === key;
}
