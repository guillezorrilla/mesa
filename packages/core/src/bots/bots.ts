import type { Agent } from '../agents/names.js';

// What `mesa bots` prints (ADR-0039), as the app reads it. The records, their rules and their
// checks are the CLI's: rust/mesa-core/src/bots/.

/** What a bot may do unasked, from the one that asks most. */
export type BotMode = 'ask' | 'edits' | 'trust';

/** A bot's record with its settings' defaults filled in, as `mesa bots list` gives it. */
export type Bot = {
  id: string;
  /** Its slug, which names its note and its branch too. */
  name: string;
  /** `<animal>-<colour>`, one of `mesa bots avatars`. */
  avatar: string;
  agent: Extract<Agent, 'claude' | 'codex'>;
  /** Where its chat runs; none in General. */
  project?: string;
  model?: string;
  effort?: string;
  permissionMode: BotMode;
  workerModel?: string;
  workerEffort?: string;
  /** How many workers at once; 0 is no limit. */
  maxWorkers: number;
  skills: string[];
  branchPrefix: string;
  showInSessions: boolean;
  /** Its worktree's branch, once made. */
  branch?: string;
  /** Since when a person has it paused (#1306). */
  paused?: { at: string };
  /** Its open Slack threads: the channel and the first words (#1421). */
  threads?: { channel: string; text: string; at: string }[];
};

/** One bot with what its note says, as `mesa bots show` gives it. */
export type BotDetail = Bot & {
  purpose: string;
  memory: string[];
  /** Its note's path in the vault. */
  note: string;
};

/** What `mesa bots set --check` says of a change: when each field applies, and which need a yes. */
export type BotCheck = {
  changes: { key: string; applies: 'now' | 'next-session'; unchanged?: string[] }[];
  widens: string[];
};

/** `mesa bots avatars`: `pick` is the one a new bot of the given name gets. */
export type BotAvatars = { animals: string[]; colors: string[]; ids: string[]; pick?: string };
