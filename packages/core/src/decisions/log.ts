import { z } from 'zod';
import { EVALUATION_STATUSES } from './evaluate.js';
import { SYSTEM_ONE_PROVIDERS } from './systemone.js';

// The Decision log (CONTEXT.md, ADR-0024): every model ask at the supervision and relevance sites
// and each done check at a turn's end (evidence),
// and every guardrail stop, one JSON line each in the profile's `decision-log/<YYYY-MM>.jsonl`,
// with what came after them: an advised note opened, a person's mark.
// Impact reads it to find approved lessons. Profile data, never the vault: a busy Board asks a
// model many times a minute, too many for receipts. It never holds a prompt or a screen.

const LOG_SITES = ['supervision', 'relevance', 'evidence', 'guardrail'] as const;

/**
 * How a decision went. A model ask is accepted, abstained, unavailable (failed, or not asked), or
 * skipped (relevance: no source shared enough words, so no model was asked). A guardrail stop is
 * blocked (it did not go on) or overridden (`--yes`, a person's yes, or `--force`).
 */
const DECISION_STATUSES = [...EVALUATION_STATUSES, 'skipped', 'blocked', 'overridden'] as const;

/** What a person can mark a Moment. */
const MARKS = ['not-right', 'helpful', 'wrong', 'irrelevant', 'outdated'] as const;
export type Mark = (typeof MARKS)[number];

/** One decision a site made: what it answered beside what the rules alone would have. */
const DecisionSchema = z.object({
  id: z.string(),
  at: z.iso.datetime(),
  site: z.enum(LOG_SITES),
  session: z.string().nullable(),
  project: z.string().nullable(),
  /** What was decided, in plain words; never the prompt or the screen. */
  question: z.string(),
  /** What the rules alone answer, when they answer this site at all. */
  rules: z.string().nullable(),
  answer: z.string().nullable(),
  by: z.enum(['rules', ...SYSTEM_ONE_PROVIDERS]),
  status: z.enum(DECISION_STATUSES),
  /** Mesa changed something: an accepted answer the rules did not give, advice sent, a stop. */
  changed: z.boolean(),
  margin: z.number().optional(),
  probabilities: z.record(z.string(), z.number()).optional(),
  latencyMs: z.number().optional(),
  /** The vault note advice named, relative to the vault. */
  note: z.string().optional(),
  /** Relevance: the session already had this note's advice, so none was sent again. */
  repeat: z.literal(true).optional(),
  /** Why the guardrail stopped, in words. */
  reason: z.string().optional(),
  override: z.enum(['yes', 'confirmed', 'force']).optional(),
});

export type DecisionLine = z.infer<typeof DecisionSchema>;
