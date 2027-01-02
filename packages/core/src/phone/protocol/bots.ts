// What the phone asks about the bots (ADR-0039): each one's Home, its chats and its items, and what the
// person does there. rpc.ts adds these calls to phoneCall and their results.
import { z } from 'zod';

/** An open Home row. A decision gate takes precedence over the worker it holds. */
const botItem = z.object({
  id: z.string(),
  title: z.string(),
  detail: z.string().optional(),
  gate: z.string().optional(),
  session: z.string().nullish(),
  /** The item's number; none on a row that is no item, or from a Mac with no item pages. */
  number: z.number().optional(),
});

const phoneBot = z.object({
  id: z.string(),
  name: z.string(),
  purpose: z.string(),
  home: z.string().nullable(),
  paused: z.boolean().optional(),
  needsYou: z.number().int().nonnegative(),
  needs: z.array(botItem),
  inProgress: z.array(botItem),
});
export type PhoneBot = z.infer<typeof phoneBot>;

/** What an item waits on the person for; `gate` and `question` have the id an answer names. */
const itemNeed = z.object({
  /** A string, so a newer Mac's kind still reaches. */
  kind: z.string(),
  text: z.string(),
  id: z.string().optional(),
  options: z.array(z.string()).optional(),
  session: z.string().optional(),
});
export type PhoneItemNeed = z.infer<typeof itemNeed>;

/** What happened to an item, as tasks/task-file.ts has it. */
const itemEntry = z.object({
  at: z.string(),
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
  by: z.string().optional(),
  from: z.string().optional(),
  to: z.string().optional(),
  worker: z.string().optional(),
  workerName: z.string().optional(),
  outcome: z.enum(['succeeded', 'failed']).optional(),
  option: z.string().optional(),
  url: z.string().optional(),
  fromBot: z.string().optional(),
  bot: z.string().optional(),
  text: z.string().optional(),
});

const phoneBotItem = z.object({
  id: z.string(),
  number: z.number(),
  title: z.string(),
  bot: z.string().optional(),
  group: z.string(),
  state: z.string(),
  outcome: z.string().optional(),
  reason: z.string().optional(),
  doneMeans: z.string().optional(),
  /** What the bot waits for before it goes on with it. */
  waiting: z.string().optional(),
  needs: z.array(itemNeed),
  dependencies: z.array(
    z.object({ id: z.string(), number: z.number(), title: z.string(), state: z.string() }),
  ),
  links: z.array(z.object({ url: z.string() })),
  workers: z.array(
    z.object({ id: z.string(), name: z.string().nullable(), state: z.string().nullable() }),
  ),
  /** The separate chat it came from. */
  chat: z.object({ session: z.string(), title: z.string() }).optional(),
  /** Oldest first, the newest 50, and how many came before them. */
  activity: z
    .array(itemEntry.nullable().catch(null))
    // A newer Mac's kind, which this version has no words for, is left out.
    .transform((all) => all.filter((entry) => entry !== null)),
  earlier: z.number(),
});
export type PhoneBotItem = z.infer<typeof phoneBotItem>;

/** Names one send, so the same one asked again after a dropped connection is not done again. */
const key = z.string().min(16).max(64);
/** The longest comment, as `mesa bots items comment` allows. */
const COMMENT_MAX = 4_000;

/** Only to a Mac whose `bots` answer says `acts`: an older one does not answer them. */
export const botCalls = [
  z.object({ method: z.literal('bots') }),
  /** The chats beside its Home. */
  z.object({ method: z.literal('bot-chats'), bot: z.string() }),
  z.object({ method: z.literal('bot-item'), id: z.string() }),
  /** Its first chat, the Home, or a `separate` one; `yes` past a guardrail ask. */
  z.object({
    method: z.literal('bot-start'),
    bot: z.string(),
    text: z.string().min(1).max(20_000),
    separate: z.boolean(),
    yes: z.boolean().optional(),
    key,
  }),
  /** An option's words, or the person's own, for the gate or question `need` of item `id`. */
  z.object({
    method: z.literal('bot-answer'),
    id: z.string(),
    need: z.string().min(1),
    text: z.string().min(1).max(COMMENT_MAX),
    yes: z.boolean().optional(),
    key,
  }),
  z.object({
    method: z.literal('bot-comment'),
    id: z.string(),
    text: z.string().min(1).max(COMMENT_MAX),
    yes: z.boolean().optional(),
    key,
  }),
  z.object({ method: z.literal('bot-pause'), bot: z.string(), paused: z.boolean() }),
] as const;

/**
 * What came of words to a bot: `held` until it is resumed, `stale` when the item asks something else by
 * now, `uncertain` when they may have arrived; `ask` and `blocked` are the guardrail's.
 */
const botSaid = z.object({
  status: z.enum(['started', 'sent', 'answered', 'held', 'stale', 'uncertain', 'ask', 'blocked']),
  session: z.string().optional(),
  reason: z.string().optional(),
});
export type BotSaid = z.infer<typeof botSaid>;

export const botResults = {
  /** `acts`: this Mac takes the other calls here; one from before them does not say so. */
  bots: z.object({ bots: z.array(phoneBot), acts: z.boolean().optional() }),
  'bot-chats': z.object({
    chats: z.array(
      z.object({
        id: z.string(),
        title: z.string(),
        standing: z.string(),
        state: z.string().nullish(),
        at: z.string().nullish(),
      }),
    ),
  }),
  'bot-item': phoneBotItem,
  'bot-start': botSaid,
  'bot-answer': botSaid,
  'bot-comment': botSaid,
  'bot-pause': z.object({ paused: z.boolean() }),
};
