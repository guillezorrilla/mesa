/** A finished linked worktree: safe to remove (CONTEXT.md, Worktree). */
export type StaleWorktree = {
  path: string;
  branch: string;
  /** Its branch is in the default branch, or its pull request merged it. */
  reason: 'merged' | 'pr-merged';
  /** On disk; null when it could not be measured. */
  sizeBytes: number | null;
  lastActivity: string;
};

/** `mesa worktrees stale`. */
export type StaleWorktrees = {
  project: string;
  /** The default branch's name. */
  base?: string;
  idleDays: number;
  rows: StaleWorktree[];
  totalBytes: number;
  /** How many were left out because they could not be read. */
  unknown: number;
};

/** `mesa worktrees preview --action remove --stale`: one token for every row. */
export type StalePreview = {
  token: string;
  rows: StaleWorktree[];
  /** The others, each with why it is not finished. */
  leftOut: { path: string; reason: string }[];
};

/** A worktree a batch removed; `branchKept` says why its branch stayed. */
export type RemovedWorktree = {
  path: string;
  branch: string;
  sizeBytes: number | null;
  branchKept?: string;
};

/** `mesa worktrees apply --stale`: it stops at the first that changed or failed. */
export type StaleRemoved = {
  rows: RemovedWorktree[];
  freedBytes: number;
  failed?: { path: string; message: string };
  left: string[];
};

/** `mesa worktrees progress`: how far a running scan and removal are. */
export type WorktreeProgress = {
  scan: { done: number; total: number; rows: StaleWorktree[] } | null;
  remove: { done: number; total: number; rows: RemovedWorktree[]; current: string } | null;
};

/** `mesa worktrees sweep`: what it removed, by project; `swept` is false within an hour of the last. */
export type Sweep = {
  swept: boolean;
  projects: { project: string; rows: RemovedWorktree[]; freedBytes: number }[];
};

/** `mesa worktrees sweep --preview`: what a sweep would remove now, by project. */
export type SweepPreview = {
  projects: {
    project: string;
    /** Its `worktrees.cleanupAfterDays`, its own or the profile's. */
    afterDays: number;
    rows: StaleWorktree[];
    totalBytes: number;
    unknown: number;
  }[];
  /** The projects that could not be read. */
  errors: { project: string; message: string }[];
};
