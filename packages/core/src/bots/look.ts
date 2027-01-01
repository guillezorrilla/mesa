// What `mesa bots look` prints (rust/mesa-core/src/bots/look_around/view.rs).
import type { BotRuns } from './bots.js';

export type LookEvery = 'off' | '4h' | 'twice' | 'morning';

/** One next step, about one thing that waits; with a link to it in one of `url`, `session`, `item`. */
export type LookSuggestion = {
  id: string;
  at: string;
  source: 'item' | 'session' | 'pull-request' | 'ticket';
  title: string;
  why: string;
  /** What to ask the bot to have it done. */
  ask: string;
  url?: string;
  session?: string;
  item?: string;
};

export type BotLook = {
  bot: string;
  every: LookEvery;
  weekdays: boolean;
  focus: string | null;
  next: string | null;
  last: {
    at: string;
    outcome: 'found' | 'nothing' | 'skipped' | 'failed';
    /** Why it was skipped (`paused`, `budget`, `agent`, `full`) or failed. */
    reason?: string;
    /** What could not be read, each with why. */
    unread?: string[];
  } | null;
  /** None until a look has run, or while it is off. */
  weeklyCost: BotRuns['weeklyCost'];
  /** Whether its agent can be held to reading; one that cannot is not turned on. */
  readsOnly: boolean;
  /** Those that wait for an answer, newest first. */
  suggestions: LookSuggestion[];
};
