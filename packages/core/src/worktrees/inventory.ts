export type WorktreeRow = {
  path: string;
  branch?: string;
  head?: string;
  main: boolean;
  state: 'ready' | 'locked' | 'stale' | 'detached' | 'recycled';
  holders: { id: string; name?: string; state: string; at: string }[];
};
