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
};
export type GitComparison = {
  checkout: Checkout;
  base: string;
  head: string;
  behind: number;
  ahead: number;
  patch: string;
  rows: DiffRow[];
};
