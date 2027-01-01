import type { DiffRow } from '../git/diff.js';
import type { CliState } from '../lib/cli-state.js';
import type { SessionState } from '../sessions/record/states.js';
import type { Bucket, PrFacts, Since } from './buckets.js';
import type { PrMergeRules } from './merge-methods.js';
import type { PrProvider } from './provider.js';
import type { PrQueue } from './queue.js';
import type { PrDraft, PrHead, PrRead, PrThread } from './reader.js';
import type { ThreadVerdict } from './verdicts.js';

/** A project's PR provider and its CLI's state; `next` is the command that unblocks it, if any. */
export type PrSetupRow = {
  project: string;
  provider: PrProvider | null;
  cli: string | null;
  state: CliState['state'] | null;
  version?: string;
  next: string | null;
  /** Its origin is on a host that is neither GitHub nor Bitbucket. */
  elsewhere?: true;
  /**
   * With no origin: the GitHub accounts gh is signed in to, each with the command that creates the
   * repository as it, its token given to that command alone.
   */
  accounts?: { login: string; active: boolean; create: string }[];
  /** With no origin: the command that installs gh and signs in first, for when no account is picked. */
  create?: string;
};

/** A session behind a PR: a bot's chat it was given in, a review of it, one that left findings on it, or one on the branch of mine. */
export type PrSession = {
  id: string;
  /** Absent for one that is gone and whose name was not kept. */
  name?: string;
  agent: string | null;
  /** The bot it belongs to, by name. */
  bot?: string;
  as: 'chat' | 'review' | 'findings' | 'branch';
  /** Its last state, once it ended; what a session does now, the board knows. */
  ended?: SessionState;
  /** Its record was removed: there is nothing to open. */
  gone?: true;
};

/** A PR and where it stands for me (CONTEXT.md, Review bucket). */
type PrStanding = Omit<PrHead, 'authorName'> & {
  project: string;
  provider: PrProvider;
  author: string;
  /** `done` in the list only with `--done`. */
  bucket: Bucket;
  since: Since;
  /** The sessions behind it, newest first; absent without any. */
  sessions?: PrSession[];
};

/** One PR in the Reviews list, with its place in the queue. */
export type PrRow = PrStanding & PrQueue;

/**
 * The list: PRs most urgent first, projects whose CLI is not ready, repos that failed to read, the
 * projects read with nothing listed, and those with some PRs that did not read, which `reason` names.
 */
export type PrList = {
  prs: PrRow[];
  blocked: PrSetupRow[];
  problems: { project: string; reason: string }[];
  quiet: string[];
  /** Absent when every PR read. */
  missing?: { project: string; reason: string }[];
};

/** The last list as it was kept (mesa prs --kept): `readAt` is null until every project was read once. */
export type KeptPrList = PrList & { readAt: string | null };

/** One PR in full (mesa prs show): its row, the detail, every thread, my Pending drafts, its files. */
export type PrDetail = PrStanding &
  Pick<PrQueue, 'draft' | 'conflict' | 'verdict' | 'mayMerge'> &
  Omit<PrRead, 'me' | 'pr' | 'threads'> & {
    state: PrFacts['state'];
    /** I wrote it, so I can neither approve it nor ask for changes. */
    mine: boolean;
    /** How it is merged; null once it is merged or closed. */
    merge: PrMergeRules | null;
    /**
     * The commit I last reviewed (null in it when the provider no longer has it) and whether the head
     * moved since; null when I never did.
     */
    reviewed: { commit: string | null; moved: boolean } | null;
    /** Every thread, mine with the latest verdict a review round gave it (CONTEXT.md, Comment verdict). */
    threads: (PrThread & { verdict?: ThreadVerdict })[];
    /** Findings held back when I finished a review: their words are in Mesa alone. */
    heldBack: PrDraft[];
  };

/** One file as it is at the PR's head (mesa prs file): untrusted text, shown plain. */
export type PrFileText = { path: string; text: string };

/**
 * What `mesa prs diff --since-review` compared with: the commit I last reviewed. `commits` counts the
 * author's own since; null when the rows are the whole diff, as the commit is `gone` or for `problem`.
 */
export type PrSince = {
  commit: string | null;
  gone: boolean;
  commits: number | null;
  problem?: string;
};

/**
 * One PR's changes (mesa prs diff): its patch, base to head, and the rows the diff views draw; since my
 * last review when that is asked, with `since` null when there was none.
 */
export type PrPatch = { patch: string; rows: DiffRow[]; since?: PrSince | null };
