import type { VaultKind } from './item.js';

/** A line of an item with a searched word in it: its number (from 1) and its text, trimmed. */
export type VaultMatch = { line: number; text: string };

export type VaultHit = {
  path: string;
  kind: VaultKind;
  project?: string;
  /** Its file name, without `.md` for a note, as Obsidian titles it. */
  title: string;
  /** The company whose library it is in; a note of the person's own has none. */
  company?: string;
  /** At most 3 lines, each at most 200 characters; none for a match on the path alone. */
  matches: VaultMatch[];
};

/** `mesa vault search`: how many items match, whether `items` stops short of that, the items. */
export type VaultSearch = {
  total: number;
  truncated: boolean;
  /** How many matches it left out: history, superseded decisions and weak matches; none with `--all`. */
  leftOut: number;
  items: VaultHit[];
  /** Why the company's notes are not among them. */
  problem?: string;
};
