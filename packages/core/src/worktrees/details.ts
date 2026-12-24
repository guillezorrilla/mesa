import type { GitOperation } from '../git/status.js';
import type { WorktreeSize } from './sizes.js';

/** What a worktree's row shows beyond Git's inventory. */
export type WorktreeDetails = {
  /** Uncommitted work: index changes, working-tree changes, and untracked files. */
  changes?: { staged: number; modified: number; untracked: number };
  /** Commits on it that the default branch does not have. */
  ahead?: number;
  /** When its folder was made: linked worktrees only. */
  createdAt?: string;
  /** The merge, rebase, cherry-pick or revert it is stopped in, if any. */
  operation?: GitOperation;
} & Partial<WorktreeSize>;
