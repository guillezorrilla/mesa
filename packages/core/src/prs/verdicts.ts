import { z } from 'zod';

/** Whether a re-review found an earlier comment of mine dealt with (CONTEXT.md, Comment verdict). */
export const VERDICT_STATES = ['addressed', 'partly', 'not'] as const;

const Verdict = z.strictObject({
  thread: z.string().min(1),
  state: z.enum(VERDICT_STATES),
  note: z.string().optional(),
  /** The review agent's confidence, 0 to 1, kept as Faro keeps its own (AGENTS.md). */
  confidence: z.number().min(0).max(1).optional(),
  round: z.number().int().positive(),
  /** The program that gave it, as the project's agent can change; absent on one kept before. */
  agent: z.string().optional(),
  at: z.string(),
});
export type CommentVerdict = z.infer<typeof Verdict>;

/** A thread's verdict as `mesa prs show` carries it: the stored one, less its thread and time. */
export type ThreadVerdict = Omit<CommentVerdict, 'thread' | 'at'>;
