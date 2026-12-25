import type { SessionReview } from '../sessions/record/record.js';

/** What a review does with its comments: leaves them as my Pending drafts, or posts them. */
export type ReviewMode = SessionReview['mode'];

/** What a project's reviews usually do with their comments (CONTEXT.md, Usual review choice). */
export type PrDefaults = { review: ReviewMode };
