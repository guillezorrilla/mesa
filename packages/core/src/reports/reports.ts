import { z } from 'zod';
import { SESSION_STATES } from '../sessions/record/states.js';
import { CriterionEvidenceSchema } from '../tasks/task-file.js';

/** What a worker says of its work with `mesa report`: done, failed, or blocked on its parent. */
export const EXPLICIT_KINDS = ['done', 'failed', 'blocked'] as const;

/**
 * A child session's news for its parent (CONTEXT.md, Child report): its turn `finished` (with the
 * last reply), it is `waiting` on a person (the tool only), or it `ended` (its final state); or
 * what it said of its work itself (`mesa report`): `done`, `failed` (each with its `outcome`), or
 * `blocked` (none: the parent must act), with the files it names; or a `question` it asks its
 * parent, with an id the answer names. A `gate` report comes from no child: a person resolved a
 * decision gate on a task the parent coordinates, so its `child` is the parent itself.
 */
export const ChildReportSchema = z.object({
  id: z.string(),
  parent: z.string(),
  child: z.string(),
  childName: z.string(),
  kind: z.enum(['finished', 'waiting', 'ended', 'question', 'gate', ...EXPLICIT_KINDS]),
  at: z.string(),
  message: z.string().optional(),
  uncertain: z.boolean().optional(),
  outcome: z.enum(['succeeded', 'failed']).optional(),
  /** A `question` report's question id, which its answer names (`mesa reports reply`). */
  question: z.string().optional(),
  /** A `gate` report's gate id, its task, and the option the person chose; `message` is its question. */
  gate: z.string().optional(),
  task: z.string().optional(),
  heldTask: z.string().optional(),
  option: z.string().optional(),
  files: z.array(z.string()).optional(),
  evidence: z.array(CriterionEvidenceSchema).optional(),
  /** An explicit report's details file (`--details`): its absolute path, never its content. */
  details: z.string().optional(),
  tool: z.string().optional(),
  state: z.enum(SESSION_STATES).optional(),
});
export type ChildReport = z.infer<typeof ChildReportSchema>;

/**
 * A worker's question for its parent (`mesa report question`): open until answered with
 * `mesa reports reply`, which records the answer, when, and who gave it (a session id, or
 * `person` from outside a Mesa window).
 */
export const QuestionSchema = z.object({
  id: z.string(),
  parent: z.string(),
  child: z.string(),
  childName: z.string(),
  text: z.string(),
  at: z.string(),
  answer: z.string().optional(),
  answeredAt: z.string().optional(),
  answeredBy: z.string().optional(),
});
export type Question = z.infer<typeof QuestionSchema>;

/**
 * A pending report as `mesa reports` lists it: with `heldUntil` while its hold lasts, and `rides`
 * when a held one (a quiet or a `done` one) goes out sooner beside its parent's next due report (dueNow).
 */
export type PendingReport = ChildReport & { heldUntil?: string; rides?: true };
