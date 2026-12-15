export type WorktreeRow = {
  path: string;
  branch?: string;
  head?: string;
  main: boolean;
  state: 'ready' | 'locked' | 'stale' | 'detached' | 'recycled';
  /** Kept out of every cleanup (`mesa worktrees pin`). */
  pinned?: boolean;
  holders: { id: string; name?: string; state: string; at: string }[];
};
