import { counted, formatBytes } from '@mesa/core/browser';

/** The sizes of `rows` together; one not measured adds nothing. */
export const totalBytes = (rows: readonly { sizeBytes?: number | null }[]) =>
  rows.reduce((sum, row) => sum + (row.sizeBytes ?? 0), 0);

/** `Removed 2 worktrees, freed 1.3 GB`. */
export const removedText = (count: number, freedBytes: number) =>
  `Removed ${counted(count, 'worktree')}, freed ${formatBytes(freedBytes)}`;
