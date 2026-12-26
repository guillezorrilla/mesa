import type { PrProvider } from './provider.js';

/** How GitHub merges a pull request, as `gh pr merge` names it; what the phone offers. */
export const MERGE_METHODS = ['squash', 'merge', 'rebase'] as const;
export type MergeMethod = (typeof MERGE_METHODS)[number];

/** Every way Mesa merges: Bitbucket has fast-forward, and no rebase that Mesa can do. */
export type PrMergeMethod = MergeMethod | 'fast-forward';

/** The ways Mesa can merge on each provider, whatever a repository there allows. */
export const MERGE_WAYS: Record<PrProvider, readonly PrMergeMethod[]> = {
  github: MERGE_METHODS,
  bitbucket: ['squash', 'merge', 'fast-forward'],
};

/** Each method as people read it, on the PR screen's Merge and the phone's. */
export const MERGE_LABELS: Record<PrMergeMethod, string> = {
  squash: 'Squash and merge',
  merge: 'Merge commit',
  rebase: 'Rebase and merge',
  'fast-forward': 'Fast-forward',
};

/** How the repository of an open pull request merges it (mesa prs show); null is what was not said. */
export type PrMergeRules = {
  /** The allowed ways, of those Mesa can do. */
  methods: PrMergeMethod[] | null;
  /** The default of the repository, or on Bitbucket of the target branch. */
  method: PrMergeMethod | null;
  /** That default in words, when Mesa cannot do it. */
  elsewhere: string | null;
  /** GitHub may merge it once its checks pass; never on Bitbucket. */
  auto: boolean;
  /** What its rules still wait for, a sentence each; a conflict is told apart. */
  blocked: string[] | null;
};
