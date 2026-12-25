import type { TreeRow } from '@mesa/core';
import { reviewing, reviewsOf } from '@mesa/core/browser';
import type { PrRef } from '@/lib/client/projects/prs';

/** The board's managed rows, the ones that can be review sessions. */
const managed = (rows: readonly TreeRow[]) => rows.flatMap((row) => (row.managed ? [row] : []));

/** The board's review sessions of `pr`, oldest round first, and the live one, opened not restarted. */
export const reviewSessionsOf = (rows: readonly TreeRow[], pr: PrRef) =>
  reviewsOf(managed(rows), pr.project, pr.number, (row) => row.alive);

/** What a list row says of the newest review session of its pull request. */
export type RowReview = {
  agent: string;
  /** Its round is in progress; an idle agent is through with it. */
  running: boolean;
  /** It leaves drafts for the person rather than posting. */
  drafts: boolean;
  /** The session still open, to go back to. */
  live?: string;
};

/** The newest review session of `pr` on the board, if it has one. */
export function rowReview(rows: readonly TreeRow[], pr: PrRef): RowReview | undefined {
  const { all, live } = reviewSessionsOf(rows, pr);
  const last = all.filter(reviewing).at(-1) ?? all.at(-1);
  if (!last) return undefined;
  return {
    agent: last.agent,
    running: reviewing(last),
    drafts: last.review?.mode === 'drafts',
    ...(live ? { live: live.id } : {}),
  };
}
