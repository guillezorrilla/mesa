import { z } from 'zod';

// The profile's tasks as `tasks.json` holds them (CONTEXT.md, Task), and how a read settles them.

/**
 * Where a task stands: `pending` while a dep has not succeeded, `ready` to start (no deps, or all
 * succeeded), `queued` awaiting Terminal delivery, `running` with a worker, then `succeeded`,
 * `failed` or `cancelled`. A waiting or running task reads `blocked` while it has an open gate.
 */
const TASK_STATES = [
  'pending',
  'ready',
  'queued',
  'running',
  'blocked',
  'succeeded',
  'failed',
  'cancelled',
] as const;

/** One thing that happened to a bot's item (CONTEXT.md, Item), written by Mesa. */
const ItemActivitySchema = z.strictObject({
  at: z.iso.datetime(),
  kind: z.enum([
    'added',
    'state',
    'started',
    'finished',
    'link',
    'question',
    'answered',
    'gate',
    'decided',
    'comment',
    'handed',
  ]),
  /** The session that did it, or `person`; none when Mesa found it out. */
  by: z.string().optional(),
  from: z.string().optional(),
  to: z.string().optional(),
  worker: z.string().optional(),
  outcome: z.enum(['succeeded', 'failed']).optional(),
  question: z.string().optional(),
  gate: z.string().optional(),
  option: z.string().optional(),
  recommend: z.string().optional(),
  url: z.string().optional(),
  link: z.string().optional(),
  /** Of `handed`: the bot that had it, and the one that has it now; none for the person. */
  fromBot: z.string().optional(),
  bot: z.string().optional(),
  text: z.string().optional(),
  /** What a comment came with, each a copy the bot reads. */
  files: z.array(z.strictObject({ name: z.string(), path: z.string() })).optional(),
});
export type ItemActivity = z.infer<typeof ItemActivitySchema>;

export const CriterionEvidenceSchema = z.strictObject({
  criterion: z.number(),
  result: z.enum(['passed', 'failed']),
  revision: z.string(),
  source: z.string(),
  assertion: z.string(),
  by: z.string(),
  digest: z.string(),
  at: z.iso.datetime(),
});

/** A unit of planned work a worker session may do, in a Task graph (CONTEXT.md, Task). */
const TaskSchema = z.strictObject({
  id: z.string(),
  spec: z.string(),
  graph: z.string(),
  /**
   * The tasks it waits on, in any graph; they existed when it was made and never change, so no
   * cycle forms. A shortcut id clash (40 random bits) is not checked.
   */
  deps: z.array(z.string()),
  /** A done report settled the task, but a required check still holds dependents. */
  checksPending: z.boolean().optional(),
  criteria: z
    .array(
      z.strictObject({
        text: z.string(),
        required: z.boolean(),
        kind: z.enum(['test', 'review']),
        status: z.enum(['unchecked', 'passed', 'failed', 'stale']),
        evidence: CriterionEvidenceSchema.optional(),
      }),
    )
    .optional(),
  state: z.enum(TASK_STATES),
  /** The session that planned it: the Caller, or `--coordinator`; none from a person outside one. */
  coordinator: z.string().optional(),
  createdAt: z.iso.datetime(),
  /** When a start claimed it (`running`), before its worker opened. */
  startedAt: z.iso.datetime().optional(),
  /** The worker session doing it, once open. */
  worker: z.string().optional(),
  /** Why it failed: its worker's `failed` report, an ending without one, or failed starts. */
  reason: z.string().optional(),
  /** Starts in a row whose session never opened; three fail the task. */
  startFailures: z.number().int().positive().optional(),
  /** The task a follow-up (`mesa worker --follow`) gives its worker more work on. */
  follows: z.string().optional(),
  /** Each earlier attempt a retry ended: its worker, how it ended and when. */
  attempts: z
    .array(
      z.strictObject({
        worker: z.string(),
        state: z.string(),
        reason: z.string().optional(),
        startedAt: z.iso.datetime().optional(),
        endedAt: z.iso.datetime(),
      }),
    )
    .optional(),
  /** A bot's item has these: its number in the profile, shown as `#41`, and what the person reads. */
  number: z.number().int().positive().optional(),
  title: z.string().optional(),
  doneMeans: z.string().optional(),
  itemKind: z.enum(['finding', 'planned']).optional(),
  nextStep: z.string().optional(),
  links: z
    .array(z.strictObject({ url: z.string(), kind: z.enum(['pull-request', 'ticket', 'link']) }))
    .optional(),
  outcome: z.enum(['recovered', 'fixed', 'not-valid', 'wont-fix', 'duplicate']).optional(),
  duplicateOf: z.string().optional(),
  confirmed: z.strictObject({ at: z.string(), text: z.string() }).optional(),
  unseen: z.strictObject({ count: z.number().int().positive(), run: z.string() }).optional(),
  snoozedUntil: z.string().optional(),
  /** When it was put aside. */
  snoozedAt: z.iso.datetime().optional(),
  /** Its last change that `activity` does not say. */
  changedAt: z.iso.datetime().optional(),
  /** The person has it: none of its bot's sessions starts it. */
  assignee: z.literal('person').optional(),
  fixes: z
    .array(
      z.strictObject({
        session: z.string().optional(),
        project: z.string().optional(),
        branch: z.string().optional(),
        url: z.string().optional(),
        state: z.enum(['open', 'draft', 'merged', 'closed']).optional(),
        mergedAt: z.iso.datetime().optional(),
      }),
    )
    .optional(),
  activity: z.array(ItemActivitySchema).optional(),
  /** How many entries of `activity` the person has seen. */
  seen: z.number().int().nonnegative().optional(),
  pins: z
    .array(z.strictObject({ path: z.string(), project: z.string(), digest: z.string() }))
    .optional(),
});
export type Task = z.infer<typeof TaskSchema>;

/**
 * A decision only a person makes on a task (CONTEXT.md, Decision gate): open until resolved with
 * one of its `options`, which records the `option` and when.
 */
const GateSchema = z.strictObject({
  id: z.string(),
  task: z.string(),
  question: z.string(),
  options: z.array(z.string()),
  /** The option whoever asked would pick. */
  recommend: z.string().optional(),
  /** The session that opened it: the Caller's; none from a person outside a Mesa window. */
  by: z.string().optional(),
  at: z.iso.datetime(),
  option: z.string().optional(),
  resolvedAt: z.iso.datetime().optional(),
});
export type Gate = z.infer<typeof GateSchema>;
