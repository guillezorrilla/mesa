// The groups of bots on the phone (ADR-0068): each in a row, one chat of it, a post and a stop. Making,
// changing and removing a group is the Mac's alone.
import { z } from 'zod';
import { botItem } from './bot-rows.js';
import { botSaid, sendKey } from './said.js';

export const botGroupRow = z.object({
  id: z.string(),
  name: z.string(),
  /** None once every bot of it was removed. */
  lead: z.string().nullable(),
  members: z.array(z.string()),
  needsYou: z.number().int().nonnegative(),
  working: z.array(z.string()),
  /** What was said last in any of its chats, and by which bot. */
  last: z.object({ at: z.string(), text: z.string(), bot: z.string().nullable() }).nullable(),
});
export type PhoneBotGroup = z.infer<typeof botGroupRow>;

const member = z.object({
  name: z.string(),
  /** `needs-you`, `working`, `next` or `idle`; a string, so a newer Mac's state still reaches. */
  state: z.string(),
  /** What it is in a team. */
  role: z.string().nullish(),
  /** The item it has in progress. */
  item: z.object({ id: z.string(), number: z.number(), title: z.string() }).optional(),
  /** What waits on the person from it, where that is no prompt of `session`. */
  need: botItem.optional(),
  /** Where that is seen: its chat in the group, else its Home. */
  session: z.string().nullable(),
});
export type PhoneGroupMember = z.infer<typeof member>;

const group = z.object({
  id: z.string(),
  /** The chat this is a look at, and every chat of the group, the first one first. */
  chat: z.string(),
  chats: z.array(z.object({ id: z.string(), title: z.string().nullable() })),
  name: z.string(),
  lead: z.string().nullable(),
  /** Who answers a post that names nobody. */
  replies: z.enum(['lead', 'everyone']),
  members: z.array(member),
  /** How many turns wait or run, which a stop ends. */
  open: z.number(),
  /** The newest, oldest first. */
  messages: z.array(
    z.object({
      n: z.number(),
      at: z.string(),
      text: z.string(),
      from: z.enum(['person', 'bot', 'mesa']),
      bot: z.string().optional(),
      to: z.array(z.string()).optional(),
      took: z.number().optional(),
    }),
  ),
  /** There are older ones on the Mac. */
  more: z.boolean(),
});
export type PhoneGroup = z.infer<typeof group>;

/** `id` is a group's or one of its chats'. */
export const botGroupCalls = [
  z.object({ method: z.literal('bot-group'), id: z.string() }),
  z.object({
    method: z.literal('bot-group-post'),
    id: z.string(),
    text: z.string().min(1).max(8_000),
    /** Its bots, a comma-separated list, or `everyone`. */
    to: z.string().min(1).max(400).optional(),
    key: sendKey,
  }),
  z.object({
    method: z.literal('bot-group-stop'),
    id: z.string(),
    /** This bot's turn alone. */
    bot: z.string().min(1).optional(),
  }),
] as const;

export const botGroupResults = {
  'bot-group': group,
  'bot-group-post': botSaid,
  /** `warning`: whose agent could not be interrupted, and works on. */
  'bot-group-stop': z.object({ stopped: z.number(), warning: z.string().nullish() }),
};
