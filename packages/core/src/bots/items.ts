import type { Question } from '../reports/reports.js';
import type { SessionState } from '../sessions/record/states.js';
import type { Gate, ItemActivity, Task } from '../tasks/task-file.js';

// A bot's items as `mesa bots items` gives them (rust/mesa-core/src/bots/items/view.rs).

/** What an item waits on the person for; `prompt` is its worker's own question or permission. */
export type ItemNeed =
  | { kind: 'gate'; gate: Gate }
  | { kind: 'question'; question: Question }
  | { kind: 'prompt'; session: string; state: SessionState };

export type ItemGroup = 'needsYou' | 'inProgress' | 'findings' | 'planned' | 'closed';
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
  createdAt: string;
  /** Something happened to it that the person has not seen. */
  unread: boolean;
  reason?: string;
  follows?: string;
  closedAt?: string | null;
};

/** A bot's items by group; `closed` is the newest 12 unless all were asked for, of `closedCount`. */
export type BotItems = Record<ItemGroup, BotItem[]> & { bot: string; closedCount: number };

/** One item with everything that happened to it, oldest first. */
export type BotItemDetail = BotItem & {
  bot: string | null;
  /** An open finding's likely project, from the session that reported it, else its bot. */
  fixProject?: string;
  dependencies: Pick<BotItem, 'id' | 'number' | 'title' | 'state'>[];
  gates: Gate[];
  activity: (ItemActivity & { workerName?: string })[];
};
