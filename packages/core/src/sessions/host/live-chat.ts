import type { PendingPrompt } from '../answer/pending.js';
import type { ChatActivity, ChatItem, SessionChat } from '../native/chat.js';

/** One line of `mesa chat --follow`: the chat at the start, then each item as it changes. */
export type ChatFollowLine =
  | ({ type: 'chat' } & SessionChat)
  | { type: 'queue'; queue: NonNullable<SessionChat['queue']> }
  | { type: 'item'; item: ChatItem }
  /** The prompt suggestion changed: a new one, or null once a message is sent. */
  | { type: 'suggestion'; text: string | null }
  /** The permission or question the agent waits on changed: a new one, or null once answered. */
  | { type: 'prompt'; prompt: PendingPrompt | null }
  /** The whole `activity` of a bot's Home again, when it changed. */
  | { type: 'activity'; activity: ChatActivity[] }
  /** `mesa chat --follow`'s answer to request `id` written on its stdin: the command's envelope. */
  | { type: 'reply'; id: string; reply: unknown }
  | { type: 'end' };
