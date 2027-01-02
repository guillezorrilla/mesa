import type { Question } from '../reports/reports.js';
import type { SessionState } from '../sessions/record/states.js';
import type { Gate, ItemActivity, Task } from '../tasks/task-file.js';
import type { BotWait } from './bots.js';

// A bot's items as `mesa bots items` gives them (rust/mesa-core/src/bots/items/view.rs).

/** What an item waits on the person for; `prompt` is its worker's own question or permission. */
export type ItemNeed =
  | { kind: 'gate'; gate: Gate }
  | { kind: 'question'; question: Question }
  | { kind: 'prompt'; session: string; state: SessionState }
  /** Its bot handed it to them, with what it said. */
  | { kind: 'handed'; at: string; by: string | null; text: string | null };

export type ItemGroup = 'needsYou' | 'inProgress' | 'findings' | 'planned' | 'closed';
/** How a closed finding ended; the last three are discards. */
export type FindingOutcome = 'recovered' | 'fixed' | 'not-valid' | 'wont-fix' | 'duplicate';
/** Where an open finding's fix stands; a merged one waits for a check that passes. */
export type FindingFix =
  | { state: 'started'; session: string }
  | { state: 'open'; url: string }
  | { state: 'merged'; url: string; at: string };
export type ItemLink = { url: string; kind: 'pull-request' | 'ticket' | 'link' };

/** One item: shown to the person by its `number`. */
export type BotItem = {
  id: string;
  number: number;
  title: string;
  group: ItemGroup;
  itemKind?: Task['itemKind'];
  nextStep?: string;
  state: Task['state'];
  doneMeans: string | null;
  deps: string[];
  links: ItemLink[];
  /** The sessions that worked on it, the one on it last. */
  workers: { id: string; name: string | null; state: SessionState | null }[];
  /** The session on it now; none while the bot does it itself. */
  worker?: string;
  needs: ItemNeed[];
  /** What the bot waits for before it goes on with it. */
  waiting?: BotWait;
  createdAt: string;
  /** Something happened to it that the person has not seen. */
  unread: boolean;
  reason?: string;
  outcome?: FindingOutcome;
  fix?: FindingFix;
  /** GitHub or Bitbucket may have news of a fix, which `mesa bots items fixes` reads. */
  fixPending?: boolean;
  /** The finding a closed duplicate repeats, by number. */
  duplicateOf?: number;
  /** When a check last saw an open finding again, and what it saw. */
  confirmed?: { at: string; text: string };
  /** How many checks looked since then and did not see it, once they are enough to doubt it. */
  unconfirmed?: number;
  /** Until when the person put it aside. */
  snoozedUntil?: string;
  /** For how many days nothing changed on it, once its bot's `staleDays` say that is long. */
  stale?: number;
  /** It was closed and is open again, with what was seen. */
  cameBack?: { at: string; text: string };
  follows?: string;
  /** The person has it, not its bot. */
  assignee?: Task['assignee'];
  /** The separate chat it came from, and that chat's title; none from the Home. */
  chat?: { session: string; title: string };
  closedAt?: string | null;
};

/** What several items changed at once became, each on its own; one alone is given as itself. */
export type ItemsChanged =
  | BotItem
  | {
      items: (
        | { id: string; ok: true; result: BotItem }
        | { id: string; ok: false; error: { code: string; message: string } }
      )[];
    };

/** An item after a comment: whether that answers what it asks, woke its bot, or is only kept. */
export type ItemCommented = BotItem & {
  comment: { as: 'answer' | 'message' | 'note'; session?: string | null; waiting?: string };
  warning?: string;
};

/** An item after it was handed over: to a bot, or with none the person, and the worker still on it. */
export type ItemHanded = BotItem & {
  handed: { from: string; to: string | null; worker: string | null };
  warning?: string;
};

/** A bot's items by group; `closed` is the newest 12 unless all were asked for, of `closedCount`. */
export type BotItems = Record<ItemGroup, BotItem[]> & { bot: string; closedCount: number };

/** What `mesa bots items fixes` read: each open finding with a fix, and what it could not read. */
export type BotFixes = {
  bot: string;
  fixes: { number: number; title: string; fix: FindingFix }[];
  failed: { number: number; message: string }[];
};

/** One item with everything that happened to it, oldest first. */
export type BotItemDetail = BotItem & {
  bot: string | null;
  /** An open finding's likely project, from the session that reported it, else its bot. */
  fixProject?: string;
  dependencies: Pick<BotItem, 'id' | 'number' | 'title' | 'state'>[];
  gates: Gate[];
  activity: (ItemActivity & { workerName?: string })[];
};
