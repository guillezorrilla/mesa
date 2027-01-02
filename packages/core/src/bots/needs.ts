import type { BotImprovements } from '../library/bots.js';
import type { Question } from '../reports/reports.js';
import type { Advice } from './advice.js';
import type { BotItem } from './items.js';
import type { BotProposal } from './proposals.js';

/** One thing that waits on the person, as `mesa bots needs` lists it (rust/mesa-core/src/bots/items/view/home.rs). */
export type PersonNeed = {
  /** Its item, question, session, proposal or advice. */
  id: string;
  /** The bot that asks. */
  bot: string;
  title: string;
  /** The session it came from, if any. */
  session?: string | null;
  at?: string | null;
} & (
  | { kind: 'item'; item: BotItem }
  | { kind: 'question'; question: Question }
  | { kind: 'prompt' }
  | { kind: 'advice'; advice: Advice }
  | { kind: 'proposal'; proposal: BotProposal }
  | { kind: 'improvements'; improvements: BotImprovements }
);
