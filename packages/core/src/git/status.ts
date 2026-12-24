import type { Checkout } from '../projects/checkout.js';

export type GitChange = {
  path: string;
  oldPath?: string;
  index: string;
  workingTree: string;
  /** Unmerged (`DD`, `AU`, `UD`, `UA`, `DU`, `AA`, `UU`): its conflict is not resolved yet. */
  conflicted?: true;
};
/** A merge, rebase, cherry-pick or revert the checkout is in the middle of. */
export type GitOperation = 'merge' | 'rebase' | 'cherry-pick' | 'revert';
export type GitStatus = {
  checkout: Checkout;
  branch: string | null;
  changes: GitChange[];
  /** The operation in progress, which a conflict stops until it is resolved; null with none. */
  operation: GitOperation | null;
  /** The hooks a commit runs here: `preCommit` while the resolved `hooks/pre-commit` is executable. */
  hooks: { preCommit: boolean };
};
