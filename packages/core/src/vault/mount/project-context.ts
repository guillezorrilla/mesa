import type { VaultCategory } from '../item.js';
import type { SessionGoal } from './session-goals.js';

export type ProjectContext = {
  project: string;
  /** Its hub, `projects/<name>.md`: its headings as written and the start of its body. */
  hub: { path: string; headings: string[]; excerpt: string } | null;
  /** The General project only: how many items the vault holds in each category. */
  counts?: Record<VaultCategory, number>;
  /** The index.md lines with a link to one of its items (General: with any link), the newest first. */
  index: string[];
  /** Its other Markdown notes, newest first. */
  notes: { path: string; title: string; modified: string }[];
  /** Its notes with `type: decision`, newest first; `when` is the day its file name starts with. */
  decisions: { title: string; path: string; when: string }[];
  /** Its earlier sessions, newest first (sessionGoals). */
  goals: SessionGoal[];
  /** What the overview left out, and the commands that read the rest. */
  more: string;
};
