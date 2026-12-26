// PR events (CONTEXT.md, PR event): what happened on the open pull request of a session's
// branch since the session started, that Mesa has not forwarded into it yet. Read with `gh`
// only; a missing or logged-out gh is a state, and finds nothing.

export type PrEventKind = 'check-failed' | 'check-fixed' | 'review' | 'comment' | 'review-comment';

export type PrEvent = {
  /** `<session>:<kind>:<pr number>:<what>`, the key the delivered ledger keeps. */
  id: string;
  session: string;
  project: string;
  kind: PrEventKind;
  at: string;
  pr: { number: number; title: string; url: string };
  /** A check's name, for a check event. */
  check?: string;
  /** Who reviewed or commented. */
  author?: string;
  /** A review's state: APPROVED, CHANGES_REQUESTED, COMMENTED, or DISMISSED. */
  state?: string;
  /** The file an inline review comment is on. */
  path?: string;
  /** The item's own link when GitHub gives one, else the pull request's. */
  url: string;
  /**
   * For a review or comment: whether its author is trusted (the repository's owner, a member, a
   * collaborator, or the CI bot). Only a trusted author's text is forwarded.
   */
  trusted?: boolean;
  /** The first words of a trusted author's review or comment, on one line, controls removed. */
  excerpt?: string;
};

export type PrProblem = {
  project: string;
  pr?: number;
  reason: 'failed' | 'timeout' | 'invalid-data';
};
