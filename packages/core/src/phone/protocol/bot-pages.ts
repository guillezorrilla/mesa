// A bot's Schedule and its memory as the phone reads them (ADR-0039). Nothing here changes either: that
// is the Mac's alone.
import { z } from 'zod';

const run = z.object({
  status: z.enum(['pending', 'queued', 'running', 'done', 'failed', 'cancelled', 'skipped']),
  at: z.string(),
  reason: z.string().nullable(),
  /** What a monitor's check recorded. */
  checked: z
    .object({
      at: z.string(),
      text: z.string(),
      found: z.boolean().optional(),
      blocked: z.string().optional(),
      failed: z.boolean().optional(),
    })
    .nullish(),
});

const scheduleRule = z.object({
  name: z.string(),
  /** One of its Heartbeat and check-ins. */
  preset: z.string().nullish(),
  on: z.boolean(),
  /** When it runs, as a sentence. */
  when: z.string(),
  /** On a clock, and not on something that happens. */
  timed: z.boolean(),
  next: z.string().nullable(),
  last: run.nullable(),
  /** Its last runs, newest first. */
  runs: z.array(run),
});
export type PhoneBotRule = z.infer<typeof scheduleRule>;

const schedule = z.object({
  /** While it is, nothing has a `next`. */
  paused: z.boolean(),
  /** Whether the Mac runs anything by itself. */
  installed: z.boolean(),
  /** It has a goal at work, without which its Heartbeat and check-ins wake nothing. */
  aimed: z.boolean(),
  rules: z.array(scheduleRule),
  waits: z.array(
    z.object({
      id: z.string(),
      note: z.string(),
      reason: z.string(),
      at: z.string().optional(),
      url: z.string().optional(),
      expiresAt: z.string().optional(),
      number: z.number().optional(),
      ended: z.string().optional(),
      held: z.string().optional(),
    }),
  ),
  look: z.object({
    every: z.enum(['off', '4h', 'twice', 'morning']),
    weekdays: z.boolean(),
    next: z.string().nullable(),
    last: z
      .object({
        at: z.string(),
        outcome: z.enum(['found', 'nothing', 'skipped', 'failed']),
        reason: z.string().optional(),
        unread: z.array(z.string()).optional(),
      })
      .nullable(),
  }),
});
export type PhoneBotSchedule = z.infer<typeof schedule>;

const memoryLine = z.object({
  text: z.string(),
  date: z.string().optional(),
  more: z.string().optional(),
});
export type PhoneMemoryLine = z.infer<typeof memoryLine>;

const memory = z.object({
  purpose: z.string(),
  /** Oldest first; one that does not fit is left out of what its next conversation starts with. */
  lines: z.array(memoryLine.extend({ number: z.number(), fits: z.boolean() })),
  leftOut: z.number(),
  /** The newest that tidy-ups took out, oldest first, and how many came before them. */
  archived: z.array(memoryLine.extend({ became: z.string() })),
  earlier: z.number(),
  /** What the last tidy-up did. */
  changes: z.array(
    z.object({
      id: z.string(),
      summary: z
        .object({
          learned: z.number(),
          replaced: z.number(),
          merged: z.number(),
          moved: z.number(),
        })
        .optional(),
    }),
  ),
  upkeep: z.object({
    every: z.string(),
    next: z.string().nullable(),
    last: z
      .object({
        at: z.string(),
        outcome: z.enum(['tidied', 'nothing', 'skipped', 'failed']),
        reason: z.string().optional(),
        change: z.string().optional(),
      })
      .nullable(),
  }),
});
export type PhoneBotMemory = z.infer<typeof memory>;

export const botPageCalls = [
  z.object({ method: z.literal('bot-schedule'), bot: z.string() }),
  z.object({ method: z.literal('bot-memory'), bot: z.string() }),
] as const;

export const botPageResults = { 'bot-schedule': schedule, 'bot-memory': memory };
