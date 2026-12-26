import type { PrFacts } from './buckets.js';
import type { MergeMethod } from './merge-methods.js';
import type { Verdict } from './queue.js';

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

/** One comment as others see it: provider text, untrusted. */
export type ThreadComment = {
  author: string;
  /** I wrote it. */
  mine: boolean;
  /** In a thread of mine: said after my last word on the pull request. */
  new?: boolean;
  at: string;
  body: string;
};

/**
 * What was said on no line. The words of a review say its verdict; on Bitbucket only an approval's or a
 * change request's do, found by its time.
 */
export type ConversationComment = ThreadComment & {
  verdict?: Verdict;
};

/** The lines a comment sits on; no line when the diff no longer shows it, or it is on the file. */
type PrLines = {
  /** The line, or the last one of a range. */
  line: number | null;
  /** The first line of a range; null on one line. */
  from: number | null;
};

/** An inline thread on a PR: who opened it (their name), where, and all that was said. */
export type PrThread = {
  id: string;
  author: string;
  /** I opened it: my progress and verdicts are about these alone. */
  mine: boolean;
  /** Mine, and someone answered it after my last word on the PR. */
  answered: boolean;
  path: string;
  /** The version its lines are of. */
  side: 'new' | 'old';
  /** The first comment's text. */
  body: string;
  resolved: boolean;
  /** The code it was about has changed since. */
  outdated: boolean;
  /** Every comment, the first one included, oldest first. */
  comments: ThreadComment[];
  /** The PR author's newest answer, if any. */
  lastReply?: { author: string; body: string };
} & PrLines;

/** A Pending draft (CONTEXT.md): mine, on the provider, seen by no one else. No path is a summary. */
export type PrDraft = {
  id: string;
  path: string | null;
  /** The version its lines are of; null for a summary. */
  side: 'new' | 'old' | null;
  body: string;
  /** The thread it answers, when it is a reply. */
  replyTo?: string;
  /** An agent's session wrote it and I have not decided on it (CONTEXT.md, Finding). */
  finding?: PrFinding;
} & PrLines;

/**
 * Which session wrote a finding (`claude` for Claude Code outside Mesa) and its agent, how it scored it
 * (1 to 10), and when; one held back has the `head` its lines are of.
 */
export type PrFinding = {
  session: string;
  /** Not known of one from before Mesa kept it. */
  agent?: string | null;
  score: number | null;
  at: string;
  head?: string | null;
};

/** What `mesa prs ask` answers: which agent, its words in Markdown, and the head it read the lines at. */
export type PrAnswer = { agent: string; answer: string; head: string | null };

/** A changed file; no counts for one whose lines the provider does not count, such as a lock file. */
export type PrFile = { path: string; additions: number | null; deletions: number | null };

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
  /** The head commit, when the provider said it. */
  headSha?: string;
  /** The base's commit as the provider last knew it. */
  baseSha?: string;
  /** The fork its head is in, on Bitbucket. */
  headRepo?: string;
  /** Of the files whose lines are counted; null when none is. */
  additions: number | null;
  deletions: number | null;
  /** The head commit's checks rolled up; null when it has none. */
  checks: 'passing' | 'failing' | 'pending' | null;
  /** Each of the head commit's checks, the ones failing first. */
  checkList: PrCheck[];
  /** GitHub auto-merge's method while it is on, else null (always null on Bitbucket). */
  autoMerge: MergeMethod | null;
  /** Every inline thread, mine and others'. */
  threads: PrThread[];
  /** What was said on no line, reviews' own words included, oldest first. */
  conversation: ConversationComment[];
  drafts: PrDraft[];
  files: PrFile[];
};
