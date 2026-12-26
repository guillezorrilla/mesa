import { z } from 'zod';
import { DECISION_SITES } from './sites.js';

// One ephemeral evaluation at a decision site (ADR-0019): a packet to the Decision model through
// Faro, read as accepted, abstained or unavailable. It writes nothing itself: whoever calls it
// decides what, if anything, is kept.

/**
 * How a call came: `automatic` beside a turn (the 3,000 ms deadline, and only at a site the model
 * qualified for), or `on-demand` from a tool or a command (10 s, any site).
 */
export const ASSIST_MODES = ['automatic', 'on-demand'] as const;
export type AssistMode = (typeof ASSIST_MODES)[number];

/** Accepted: decisive enough to act on. Abstained: an answer came, not decisive enough. */
export const EVALUATION_STATUSES = ['accepted', 'abstained', 'unavailable'] as const;

export const EvaluationSchema = z.strictObject({
  site: z.enum(DECISION_SITES),
  mode: z.enum(ASSIST_MODES),
  status: z.enum(EVALUATION_STATUSES),
  /**
   * A site the model did not pass the quality gate at, asked on demand, or an automatic call at a
   * site it is not proven at, which the person opted into (siteMode).
   */
  experimental: z.literal(true).optional(),
  /** The model's pick: an option of the Choice, or the Noul's lean. */
  answer: z.union([z.string(), z.boolean()]).optional(),
  /** Its probabilities: per option, or the Noul's P(true). */
  probabilities: z.union([z.record(z.string(), z.number()), z.number()]).optional(),
  margin: z.number().optional(),
  acceptAt: z.number().optional(),
  /** The model id that answered. */
  model: z.string().optional(),
  /** The input tokens the model counted for the call. */
  inputTokens: z.number().optional(),
  /** Why no answer came. */
  reason: z.string().optional(),
  latencyMs: z.number(),
  costUsd: z.number().optional(),
  /** Answered from the session's ready answers, with no call. */
  cached: z.literal(true).optional(),
});
export type Evaluation = z.infer<typeof EvaluationSchema>;
