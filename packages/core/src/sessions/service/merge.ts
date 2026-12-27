import type { BranchMerge } from '../../git/merge.js';

/** A worker's branch merged into its parent's checkout, or the files that stopped it. */
export type SessionMerge = BranchMerge & {
  child: string;
  into: string;
  branch: string;
  /** The checkout it merged into. */
  checkout: string;
};

/** A Crew selection in merge order, starting with the target checkout. */
export type MergePreview = {
  project: string;
  heads: { id: string; branch: string; path: string; oid: string; skipped: string[] }[];
  notice: string;
  revisions: string;
  overlaps: { path: string; workers: string[] }[] | null;
  stale: boolean;
  clean?: boolean;
  conflict?: { worker: string; against: string[]; paths: string[] };
  check?: import('../../checks/check-text.js').CheckResult;
};
