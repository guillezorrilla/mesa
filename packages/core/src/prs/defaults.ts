import type { SessionReview } from '../sessions/record/record.js';

/** What a review does with its comments: leaves them as my Pending drafts, or posts them. */
export type ReviewMode = SessionReview['mode'];

/** The two ways as a person picks one, and what each says it does; `on` is where the comments go. */
export const REVIEW_WAYS: Record<ReviewMode, { title: string; text: (on: string) => string }> = {
  drafts: {
    title: 'Leave drafts for me',
    text: () => 'Only you see them. You keep or discard each one.',
  },
  post: {
    title: 'Post the comments directly',
    text: (on) => `They go on ${on} in your name when Claude is done. It never approves.`,
  },
};

/**
 * What a project's reviews usually do with their comments (CONTEXT.md, Usual review choice), and
 * the score out of 10 a finding needs to be written at all.
 */
export type PrDefaults = { review: ReviewMode; bar: number };
