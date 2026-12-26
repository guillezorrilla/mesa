import type { SessionReview } from '../sessions/record/record.js';
import { canPost } from './review-sessions.js';

type Review = SessionReview | null | undefined;

/** A review session that only its prompt keeps from posting: its agent takes no deny rules. */
export const promptGuarded = (agent: string, review: Review) => Boolean(review) && !canPost(agent);

/** What the CLI and the app say of a review session that only its prompt guards. */
export const PROMPT_ONLY = 'guarded by its prompt only (no deny rules for this agent)';
