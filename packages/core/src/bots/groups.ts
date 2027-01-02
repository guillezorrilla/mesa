import type { ChatActivity } from '../sessions/native/chat.js';
import type { BotItem } from './items.js';

/** A turn of a bot in a group that waits or runs (`mesa bots groups show`). */
export type GroupTurn = {
  bot: string;
  state: 'waiting' | 'starting' | 'running';
  /** When it was started; null while it waits. */
  at: string | null;
  /** The chat it runs in; null until it was typed there. */
  session: string | null;
};

/** A group of bots and the person in one chat (ADR-0068), its bots by name. */
export type BotGroup = {
  id: string;
  /** The chat this is a look at: the group's own id for its first one. */
  chat: string;
  /** Its chats, the first one first. */
  chats: GroupChat[];
  name: string;
  members: string[];
  /** Gives the final answer; null when every bot of it was removed. */
  lead: string | null;
  /** The person's rules, which each member gets at every turn. */
  rules: string | null;
  /** Who answers a post that names nobody. */
  replies: 'lead' | 'everyone';
  /** What all its bots share a week; null for no such limit. */
  budgetUsdPerWeek: number | null;
  /** Made as a team, so its bots can be removed with it. */
  team: boolean;
  /** What each bot of a team is in it, as "developer", by the bot's name. */
  roles: Record<string, string>;
  open: GroupTurn[];
};

/** One chat of a group: its title is what was said first in it, and its first one has none. */
export type GroupChat = { id: string; title: string | null; at: string | null };

export type GroupRow = BotGroup & {
  lastAt: string | null;
  /** What was said last in any of its chats, and by which bot; null before anything was. */
  last: { at: string; chat: string; text: string; bot: string | null } | null;
};

export type GroupMessage = {
  n: number;
  at: string;
  text: string;
  from: 'person' | 'bot' | 'mesa';
  /** Who said it, when a bot did. */
  bot?: string;
  /** Whom the person asked: bots, or everyone. */
  to?: string[];
  /** How long the bot worked on it, in ms. */
  took?: number;
};

/** What happened to an item of a bot of the group, and which bot did it, when one did. */
export type GroupEntry = Extract<ChatActivity, { item: unknown }> & { who?: string };
export type GroupItem = BotItem & { bot: string };

export type GroupDetail = BotGroup & {
  messages: GroupMessage[];
  /** There are older ones. */
  more: boolean;
  /** Oldest first. */
  activity: GroupEntry[];
  /** The open ones, then the newest closed. */
  items: GroupItem[];
};
