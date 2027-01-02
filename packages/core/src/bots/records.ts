import type { UsageTotals } from '../usage/records.js';
import type { BotGoal } from './bots.js';

// What `mesa bots usage`, `reports`, `dashboard`, `pause`, `export` and `import` print.

/** What a bot used over its last `days` (rust/mesa-core/src/bots/usage.rs). */
export type BotUsage = Omit<UsageTotals, 'events'> & {
  bot: string;
  days: number;
  turns: number;
  lastUsed: string | null;
  models: { model: string; totals: UsageTotals }[];
};

/** One report of a bot: a note in the vault. */
export type BotReport = { path: string; title: string | null; created: string | null };

/** A version of a bot's dashboard, and when it was written or kept. */
export type DashboardVersion = { text: string; at: string | null };
/** `draft` is what the bot wrote since the person kept `kept`. */
export type BotDashboard = {
  bot: string;
  path: string;
  draft: DashboardVersion | null;
  kept: DashboardVersion | null;
};

/** What pausing or resuming one of several bots did. */
export type BotEach = {
  items: (
    | { name: string; ok: true; result: { running?: number; stopped?: unknown[] } }
    | { name: string; ok: false; error: { code: string; message: string } }
  )[];
};

/** A chat or worker that `mesa bots chats <name> --search` found; `said` is where, when not in its title. */
export type FoundChat = {
  id: string;
  name?: string;
  what: 'home' | 'chat' | 'thread' | 'worker';
  at: string;
  endedAt?: string;
  said?: { role: string; at: string | null; excerpt: string };
};
/** `truncated`: some text, or some of those it found, was left out. */
export type FoundChats = { bot: string; chats: FoundChat[]; truncated: boolean };

/** What closing several separate chats did, each by its session. */
export type ChatsClosed = {
  items: (
    | { session: string; ok: true }
    | { session: string; ok: false; error: { code: string; message: string } }
  )[];
};

/** What a bot's file holds (rust/mesa-core/src/bots/bot_file.rs); one written by hand can leave out what it has none of. */
export type BotFile = {
  name: string;
  purpose: string;
  goals?: (Pick<BotGoal, 'text' | 'state'> & { milestones?: { text: string }[] })[];
  rules?: { name: string; prompt: string }[];
  checkIns?: Record<string, string>;
  agent: string;
  model?: string;
  effort?: string;
  skills?: string[];
  lessons?: string[];
};
/** A bot's file before it is written, then written. */
export type BotExport = { bot: string; file: string; contents: BotFile; written: boolean };
/** A bot's file before a bot is made of it, and what this Mesa has no use for. */
export type BotImportPlan = { name: string; contents: BotFile; skipped: string[]; made: false };

/** What a bot gets with a session or a worktree it is handed, and what stops for it. */
export type HandedWork = {
  bot: string;
  project: string;
  folder: string;
  /** None for a folder on no branch, which gets a new one. */
  branch: string | null;
  /** How many files are not committed, and the first of them. */
  changed: number;
  changes: string[];
  /** The conversation that led here, which the bot can read. */
  conversation: { session: string; title: string; agent: string } | null;
  /** The sessions in that folder; `asks` for one the person is asked about first. */
  stops: { session: string; title: string; agent: string; asks: boolean; doing: string }[];
};
