/** A checkout's size on disk, as a worktree row carries it: null when it could not be measured. */
export type WorktreeSize = { sizeBytes: number | null; sizeAt: string };
