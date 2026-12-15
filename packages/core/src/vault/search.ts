import type { VaultKind } from './item.js';

/** A line of an item with a searched word in it: its number (from 1) and its text, trimmed. */
export type VaultMatch = { line: number; text: string };

export type VaultHit = {
  path: string;
  kind: VaultKind;
  project?: string;
  /** Its file name, without `.md` for a note, as Obsidian titles it. */
  title: string;
  /** At most 3 lines, each at most 200 characters; none for a match on the path alone. */
  matches: VaultMatch[];
};

/** `mesa vault search`: how many items match, whether `items` stops short of that, the items. */
export type VaultSearch = { total: number; truncated: boolean; items: VaultHit[] };
