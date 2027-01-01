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
  name: string;
  members: string[];
  /** Gives the final answer; null when every bot of it was removed. */
  lead: string | null;
  /** The person's rules, which each member gets at every turn. */
  rules: string | null;
  /** What all its bots share a week; null for no such limit. */
  budgetUsdPerWeek: number | null;
  /** Made as a team, so its bots can be removed with it. */
  team: boolean;
  open: GroupTurn[];
};

export type GroupRow = BotGroup & { lastAt: string | null };

export type GroupMessage = {
  n: number;
  at: string;
  text: string;
  from: 'person' | 'bot' | 'mesa';
  /** Who said it, when a bot did. */
  bot?: string;
  /** Whom the person asked: a bot, or everyone. */
  to?: string;
  /** How long the bot worked on it, in ms. */
  took?: number;
};

export type GroupDetail = BotGroup & { messages: GroupMessage[] };
