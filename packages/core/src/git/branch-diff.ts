import type { Checkout } from '../projects/checkout.js';
import type { DiffRow } from './diff.js';

export type GitBranchDiff = {
  checkout: Checkout;
  /** The branch the checkout is on, null when its HEAD is detached. */
  branch: string | null;
  /** The ref the checkout branched from, as given or the project's default branch. */
  base: string;
  /** Where the checkout left `base`: everything after it, committed or not, is in the patch. */
  mergeBase: string;
  /** Commits on HEAD since the merge-base. */
  ahead: number;
  /** Untracked files past the cap, left out of the patch. */
  omitted: number;
  patch: string;
  rows: DiffRow[];
};
