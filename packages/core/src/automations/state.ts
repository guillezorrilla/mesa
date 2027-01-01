import { z } from 'zod';
import { DecisionSchema } from '../decisions/types.js';
import { ULID } from '../lib/ids.js';
import { AutomationRuleSchema, PR_EVENTS } from './schema.js';

const TriggerSchema = z.strictObject({
  kind: z.enum(['cron', 'file', 'state', 'pr', 'ticket', 'asked', 'once', 'manual']),
  at: z.iso.datetime(),
  session: z.string().optional(),
  previous: z.string().optional(),
  value: z.string(),
  confidence: z.number().min(0).max(1).optional(),
  source: z.string().optional(),
  decision: DecisionSchema.optional(),
  pr: z.number().int().positive().optional(),
  event: z.enum(PR_EVENTS).optional(),
  url: z.string().optional(),
  // A pr event's pull request, branch, check, review state and author.
  prUrl: z.string().optional(),
  branch: z.string().optional(),
  // What it merged into, the tags of a release, and which look at it this is.
  into: z.string().optional(),
  tag: z.string().optional(),
  look: z.string().optional(),
  check: z.string().optional(),
  state: z.string().optional(),
  author: z.string().optional(),
  trusted: z.boolean().optional(),
  excerpt: z.string().optional(),
  view: z.string().optional(),
  // An ask of a bot: its ticket, its author's login, and whether they may not ask.
  ticket: z.string().optional(),
  login: z.string().optional(),
  refused: z.boolean().optional(),
  // When it was written, and since when asks there are held for the person's yes.
  said: z.iso.datetime().optional(),
  held: z.iso.datetime().optional(),
});
const RunSchema = z.strictObject({
  id: z.string().regex(ULID),
  rule: AutomationRuleSchema,
  trigger: TriggerSchema,
  status: z.enum(['pending', 'queued', 'running', 'done', 'failed', 'cancelled', 'skipped']),
  approved: z.boolean().default(false),
  via: z.enum(['phone', 'cli']).optional(),
  startedAt: z.iso.datetime().optional(),
  endedAt: z.iso.datetime().optional(),
  result: z.record(z.string(), z.unknown()).optional(),
  reason: z.string().optional(),
});
export type AutomationRun = z.infer<typeof RunSchema>;
const StateSchema = z.strictObject({
  installed: z.boolean(),
  stopping: z.boolean().optional(),
  operation: z.strictObject({ token: z.string(), pid: z.number().int().positive() }).optional(),
  observations: z.record(z.string(), z.string()),
  observedAt: z.iso.datetime().optional(),
  // Each pr rule's project: its forge and whether its CLI read on the last tick.
  forges: z
    .record(
      z.string(),
      z.object({
        provider: z.enum(['github', 'bitbucket']).nullable(),
        cli: z.enum(['gh', 'twg']).optional(),
        state: z.string(),
        reason: z.string().optional(),
        // The events that did not read while the rest did, each with why: merged, released.
        unread: z.record(z.string(), z.string()).optional(),
      }),
    )
    .optional(),
  // Each ticket rule's project: its tracker and whether its followed views read on the last tick.
  trackers: z
    .record(
      z.string(),
      z.object({
        provider: z.string().nullable(),
        state: z.string(),
        reason: z.string().optional(),
        connect: z.string().optional(),
      }),
    )
    .optional(),
  worker: z.strictObject({ token: z.string(), pid: z.number().int().positive() }).optional(),
  // ponytail: full profile ledger; partition if its size makes reads expensive.
  runs: z.array(RunSchema),
});
export type AutomationState = z.infer<typeof StateSchema>;
