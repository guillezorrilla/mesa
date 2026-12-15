import type { PrFacts } from './buckets.js';
import type { MergeMethod } from './merge-methods.js';

/** What a list row names about a PR, besides its bucket. */
export type PrHead = {
  number: number;
  title: string;
  url: string;
  branch: string;
  updatedAt: string;
  /** The author as people read them (a GitHub login, a Bitbucket display name); `author` is the id. */
  authorName: string;
};

/** An inline thread on a PR: who opened it (an id, as in PrFacts), where, and its last reply. */
export type PrThread = {
  id: string;
  author: string;
  path: string;
  line: number | null;
  body: string;
  resolved: boolean;
  /** The newest comment after the first, if any. */
  lastReply?: { author: string; body: string };
};

/** A Pending draft (CONTEXT.md): mine, on the provider, seen by no one else. No path is a summary. */
export type PrDraft = {
  id: string;
  path: string | null;
  line: number | null;
  body: string;
  /** The thread it answers, when it is a reply. */
  replyTo?: string;
};

export type PrFile = { path: string; additions: number; deletions: number };

/** One check on the head commit (a CI run or a commit status) and where its details are. */
export type PrCheck = {
  name: string;
  state: 'passing' | 'failing' | 'pending' | 'skipped';
  url?: string;
};

/** One PR read in full for its detail: the list's facts plus threads, my drafts and files. */
export type PrRead = {
  me: string;
  pr: PrHead & PrFacts;
  /** The PR's description as its author wrote it: untrusted text, shown plain. */
  body: string;
  base: string;
  /** The ref on origin a review fetches its head from: GitHub's pull/<n>/head, Bitbucket's source branch. */
  headRef: string;
  additions: number;
  deletions: number;
  /** The head commit's checks rolled up; null when it has none. */
  checks: 'passing' | 'failing' | 'pending' | null;
  /** Each of the head commit's checks, the ones failing first. */
  checkList: PrCheck[];
  /** GitHub auto-merge's method while it is on, else null (always null on Bitbucket). */
  autoMerge: MergeMethod | null;
  threads: PrThread[];
  drafts: PrDraft[];
  files: PrFile[];
};
