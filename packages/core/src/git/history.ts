import type { Checkout } from '../projects/checkout.js';
import type { DiffRow } from './diff.js';

export type GitGraphCommit = {
  oid: string;
  parents: string[];
  subject: string;
  author: string;
  authoredAt: string;
  /** Branch, remote and tag names pointing at this commit, as `git log %D` prints them. */
  refs: string[];
};
export type GitGraphRow = { graph: string; commit?: GitGraphCommit };
export type GitGraph = {
  checkout: Checkout;
  branch?: string;
  rows: GitGraphRow[];
  commits: number;
  /** Older commits follow; `--skip` asks for them. */
  more: boolean;
  /** A review session's checkout, which takes no commit action. */
  reviewed: boolean;
};
/** A commit as `mesa git log` lists it; `path` is the file's name in it, of one file's history. */
export type GitLogCommit = GitGraphCommit & { path?: string };
export type GitLog = { checkout: Checkout; commits: GitLogCommit[]; more: boolean };
/** What `mesa git checkout`, `cherry-pick` and `revert` did with a commit. */
export type GitCommitAction = {
  checkout: Checkout;
  action: 'checkout' | 'cherry-pick' | 'revert';
  commit: string;
  head: string;
  /** It stopped on conflicts, which the checkout's banner shows. */
  conflicts: boolean;
};
/** A run of lines one commit changed last; no commit: not committed yet. */
export type GitBlameRange = {
  line: number;
  end: number;
  commit: Pick<GitGraphCommit, 'oid' | 'parents' | 'author' | 'authoredAt' | 'subject'> | null;
};
export type GitBlame = { checkout: Checkout; path: string; ranges: GitBlameRange[] };
export type GitComparison = {
  checkout: Checkout;
  base: string;
  head: string;
  behind: number;
  ahead: number;
  patch: string;
  rows: DiffRow[];
};
