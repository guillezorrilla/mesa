/** A session's pull request as its card shows it. */
export type BranchPullRequest = {
  number: number;
  state: 'open' | 'draft' | 'merged' | 'closed';
  url: string;
};
