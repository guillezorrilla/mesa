import type { BranchMerge } from '../../git/merge.js';

/** A worker's branch merged into its parent's checkout, or the files that stopped it. */
export type SessionMerge = BranchMerge & {
  child: string;
  into: string;
  branch: string;
  /** The checkout it merged into. */
  checkout: string;
};
