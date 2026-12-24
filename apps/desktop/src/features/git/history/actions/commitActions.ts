import type { GitGraphCommit } from '@mesa/core';

/** What a commit's menu and its page can do with it; Copy hash asks nothing. */
export type CommitAction = 'checkout' | 'cherryPick' | 'revert' | 'branch';

/** Each action's name, and what it will do to `branch` (none: a detached HEAD), said before it does. */
export const COMMIT_ACTIONS: Record<
  CommitAction,
  { name: string; will: (commit: GitGraphCommit, branch: string | null) => string }
> = {
  checkout: {
    name: 'Check out',
    will: () =>
      'The checkout goes to this commit with no branch (a detached HEAD). A commit made there is on no branch until you create one.',
  },
  cherryPick: {
    name: 'Cherry-pick',
    will: (_, branch) =>
      `Adds a new commit to ${branch ?? 'the detached HEAD'} with this commit's changes. A conflict stops it, to resolve in Changes.`,
  },
  revert: {
    name: 'Revert',
    will: (_, branch) =>
      `Adds a new commit to ${branch ?? 'the detached HEAD'} that undoes this one, which stays in the history. A conflict stops it, to resolve in Changes.`,
  },
  branch: {
    name: 'Create branch here',
    will: () => 'Makes a branch that starts at this commit. The checkout stays where it is.',
  },
};
