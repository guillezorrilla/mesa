import type { PrCheck } from './reader.js';

/** One check of a pull request's head as `mesa prs checks` gives it. */
export type CheckedRun = PrCheck & {
  /** What `mesa prs log` takes to print its log; none while it runs, or for another app's check. */
  log?: string;
  seconds?: number;
  /** A Bitbucket pipeline's steps. */
  steps?: CheckedRun[];
};

/** A comment on a pull request, or a thread by its first one: untrusted text, shown plain. */
export type PrComment = {
  id: string;
  author: string;
  bot: boolean;
  /** None for one on the whole pull request. */
  path: string | null;
  line: number | null;
  url?: string;
  body: string;
  at: string;
  resolved: boolean;
  replies: { author: string; bot: boolean; body: string }[];
};

/** A branch's pull request with its checks and comments (`mesa prs checks`); `pr` is null with none. */
export type PrChecks = {
  project: string;
  provider: 'github' | 'bitbucket';
  pr: {
    number: number;
    title: string;
    url: string;
    state: 'open' | 'draft' | 'merged' | 'closed';
    branch: string;
    base: string;
  } | null;
  /** The checks rolled up; null when it has none. */
  state: 'passing' | 'failing' | 'pending' | null;
  /** The ones failing first. */
  checks: CheckedRun[];
  comments: PrComment[];
};

/** A pull request just made (`mesa prs create`). */
export type PrCreated = {
  project: string;
  provider: 'github' | 'bitbucket';
  number: number;
  url: string;
  branch: string;
  base: string;
  draft: boolean;
};

/** The end of one check's log (`mesa prs log`), and how many lines it has in all. */
export type CheckLog = { lines: string[]; total: number };
