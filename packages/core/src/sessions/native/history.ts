/** A bounded view of native conversations; Mesa never copies or edits their transcripts. */
export type NativeHistoryRow = {
  agent: 'claude' | 'codex';
  id: string;
  cwd: string;
  updatedAt: string;
  /** Its native name (native-name.ts), when it has one. */
  name?: string;
  /** A short first request for an unnamed conversation, never from another profile. */
  prompt?: string;
  importedAs?: string;
  heldElsewhere?: true;
};
export type NativeHistory = {
  rows: NativeHistoryRow[];
  total: number;
  unsupported: { agent: 'antigravity'; reason: string }[];
};

/** The agents whose native conversations Mesa cannot list, and why. */
export const UNSUPPORTED_HISTORY = [
  { agent: 'antigravity' as const, reason: 'No qualified native CLI history source' },
];
