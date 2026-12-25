// The Review bucket (CONTEXT.md): where a PR stands for me, computed from its events alone, the
// same rule for every provider. Judging whether a comment was addressed is a review session's job.

/** need: asked and not reviewed yet; updated: news since my last word; waiting: none; done: approved or closed; other: not for me. */
export type Bucket = 'need' | 'updated' | 'waiting' | 'done' | 'other';

/** What a provider tells Mesa about one PR, every time an ISO timestamp, every person a login. */
export type PrFacts = {
  author: string;
  state: 'open' | 'merged' | 'closed';
  /** My review is requested. */
  requested: boolean;
  reviews: { author: string; state: 'approved' | 'changes' | 'commented'; at: string }[];
  /** Conversation and inline comments, replies included. */
  comments: { author: string; at: string }[];
  commits: string[];
  /** Inline threads: who opened each, and whether it is resolved. */
  threads: { author: string; resolved: boolean }[];
};

/** The listed buckets, most urgent first, each with the heading people read. */
export const BUCKET_LABELS = {
  need: 'Needs your review',
  updated: 'Updated since your review',
  waiting: 'Waiting on the author',
  other: 'Not for you',
} as const satisfies Record<Exclude<Bucket, 'done'>, string>;

/** A listed bucket's place, most urgent first: the order of BUCKET_LABELS. */
export const bucketRank = (bucket: Exclude<Bucket, 'done'>) =>
  Object.keys(BUCKET_LABELS).indexOf(bucket);

/** Where one PR stands for me: my pending drafts waiting to be submitted first, else its bucket. */
export const prStatus = (pr: { bucket: Bucket; drafts: readonly unknown[] }): 'drafts' | Bucket =>
  pr.drafts.length ? 'drafts' : pr.bucket;

/**
 * How far the author got with my threads: with verdicts from a re-review (CONTEXT.md, Comment
 * verdict), the ones addressed or partly addressed; else the ones resolved on the provider.
 */
export function threadProgress(pr: {
  since: Pick<Since, 'resolved' | 'threads'>;
  threads: readonly { mine: boolean; resolved: boolean; verdict?: { state: string } }[];
}): { done: number; of: number; by: 'verdicts' | 'resolved' } {
  const mine = pr.threads.filter((t) => t.mine);
  if (!mine.some((t) => t.verdict))
    return { done: pr.since.resolved, of: pr.since.threads, by: 'resolved' };
  // A thread the re-review gave no verdict counts by the provider: resolved is addressed.
  const done = mine.filter((t) => (t.verdict ? t.verdict.state !== 'not' : t.resolved));
  return { done: done.length, of: mine.length, by: 'verdicts' };
}

/** The bucket asks something of me: a first review, or a look at what changed since mine. */
export const actionable = (bucket: Bucket) => bucket === 'need' || bucket === 'updated';

/**
 * The evidence a row shows: when I last reviewed or commented (null: never), the commits and
 * author replies since, and my threads resolved.
 */
export type Since = {
  lastWord: string | null;
  commits: number;
  replies: number;
  resolved: number;
  threads: number;
};

/**
 * Where a comment sits, as people read it: `path:line` (`path:first-last` for a range, and `(old)`
 * for the old version), the file alone, or the review summary.
 */
export function commentPlace(c: {
  path: string | null;
  line: number | null;
  from?: number | null;
  side?: 'new' | 'old' | null;
}) {
  if (!c.path) return 'Review summary';
  if (!c.line) return c.path;
  return `${c.path}:${c.from ? `${c.from}-` : ''}${c.line}${c.side === 'old' ? ' (old)' : ''}`;
}
