import type { Evaluation } from './evaluate.js';
import type { Source } from './packet.js';

export type ScopedContext = {
  session: string;
  project: string;
  query: string;
  /** Kept whatever the ranking says: the session's saved goal and its project hub's headings. */
  required: { goal?: string; hub?: { path: string; headings: string[] } };
  /** The sources sent, ranked when the answer was accepted, else in their original order. */
  sources: Source[];
  evaluation: Evaluation;
  advice: string;
};
