import type { RemovedWorktree, StaleWorktree, StaleWorktrees } from '@mesa/core';
import type { Client } from '@/lib/client';

/** A project's Review worktrees: its scan, what is checked, and the removal that runs. */
export type Review = {
  open: boolean;
  /** The last scan that ended, less what was removed or pinned since. */
  scan?: StaleWorktrees;
  scannedAt?: string;
  /** The scan that runs, its rows as they arrive. */
  scanning?: { done: number; total: number; rows: StaleWorktree[] };
  /** Checked is the default, so only what was unchecked is kept. */
  unchecked: ReadonlySet<string>;
  /** Whether the lost registrations go too. */
  forget: boolean;
  /** The removal that runs. */
  removing?: { total: number; rows: RemovedWorktree[]; current?: string };
  /** Why each one a removal stopped at stayed, by path. */
  failed: Readonly<Record<string, string>>;
  /** How many cleanup sweeps removed some of the project's worktrees, so its cards reload. */
  swept: number;
  /** What the removal that stopped had removed. */
  stopped?: { count: number; freedBytes: number };
};

export type ReviewStore = {
  get: () => Review;
  set: (change: Partial<Review>) => void;
  subscribe: (listener: () => void) => () => void;
};

function createReview(): ReviewStore {
  let review: Review = { open: false, unchecked: new Set(), forget: true, failed: {}, swept: 0 };
  const listeners = new Set<() => void>();
  return {
    get: () => review,
    set: (change) => {
      review = { ...review, ...change };
      for (const listener of listeners) listener();
    },
    subscribe: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

/** `scan` less the worktrees at `gone`. */
export const without = (scan: StaleWorktrees | undefined, gone: readonly { path: string }[]) => {
  const paths = new Set(gone.map((row) => row.path));
  return scan && { ...scan, rows: scan.rows.filter((row) => !paths.has(row.path)) };
};

/** Each project's review for as long as the app runs, so a closed dialog's scan and boxes stay. */
const reviews = new WeakMap<Client, Map<string, ReviewStore>>();

export function reviewOf(client: Client, project: string): ReviewStore {
  const all = reviews.get(client) ?? new Map<string, ReviewStore>();
  reviews.set(client, all);
  const found = all.get(project) ?? createReview();
  all.set(project, found);
  return found;
}

/** A cleanup sweep removed `gone` from the project: its review drops them, and its cards reload. */
export function dropSwept(client: Client, project: string, gone: readonly { path: string }[]) {
  const review = reviewOf(client, project);
  const { scan, swept } = review.get();
  review.set({ scan: without(scan, gone), swept: swept + 1 });
}
