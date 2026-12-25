import type { SessionReview } from '../sessions/record/record.js';

/** What a project's reviews usually do with their comments (CONTEXT.md, Usual review choice). */
export type PrDefaults = { review: SessionReview['mode'] };
