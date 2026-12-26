// A PR's place in the review queue (CONTEXT.md, Review bucket), decided in Rust (rust/mesa-core/src/prs/queue).

/** Whose turn it is: mine, ready to merge, someone else's, or over; `mine` is one I wrote, in no turn. */
type Turn = 'you' | 'ready' | 'waiting' | 'done' | 'mine';

/**
 * Why. `unsent`: I have drafts I did not send; `draft`: the PR itself is a draft; `other`: it is not
 * for me (--all). Of one I wrote: `changes`, `comments` (open ones), `approved` or `unreviewed`.
 */
type Reason =
  | 'unsent'
  | 'replies'
  | 'updated'
  | 'asked'
  | 'approved'
  | 'changes'
  | 'commented'
  | 'comments'
  | 'unreviewed'
  | 'conflict'
  | 'draft'
  | 'merged'
  | 'closed'
  | 'other';

export type Verdict = 'approved' | 'changes' | 'commented';

/** What a list row shows beside its bucket. A null is a fact the provider did not say. */
export type PrQueue = {
  turn: Turn;
  reason: Reason;
  /** Everyone's inline threads, and how many of mine have a reply newer than my last word. */
  threads: { open: number; total: number; replied: number } | null;
  /** The head's checks and how many fail; `none` when it has no checks. */
  checks: { state: 'passing' | 'failing' | 'pending' | 'none'; failing: number } | null;
  /** The reviewers other than me and the author. */
  reviewers: { name: string; verdict: Verdict | 'unanswered' }[];
  additions: number | null;
  deletions: number | null;
  files: number | null;
  draft: boolean | null;
  /** It conflicts with its base. */
  conflict: boolean | null;
  /** My last verdict; null when I gave none. */
  verdict: Verdict | null;
  /** My Pending drafts. */
  unsent: number | null;
  /** Whether I may merge in its repository; null when that did not read. */
  mayMerge: boolean | null;
  /** Its head commit. */
  headSha: string | null;
  /** The findings on it I have not decided on, the ones held back too. */
  undecided: number;
};
