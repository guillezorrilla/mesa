import type { Checkout } from '../projects/checkout.js';

/** A file whose changes were thrown away: a tracked one went back to HEAD, an untracked one was deleted. */
export type DiscardedFile = { path: string; oldPath?: string; untracked: boolean };
export type GitDiscard = { checkout: Checkout; discarded: DiscardedFile[] };
