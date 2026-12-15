import type { PendingPrompt } from './pending.js';

export type Answered = {
  answered: true;
  session: string;
  project: string;
  prompt: string;
  kind: Extract<PendingPrompt, { status: 'pending' }>['kind'];
  summary: string;
  /** The option chosen, or none for a typed answer. */
  option?: string;
  /** The option's label, or the typed text. */
  answer: string;
};
