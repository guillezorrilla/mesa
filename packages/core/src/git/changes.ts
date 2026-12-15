import type { Checkout } from '../projects/checkout.js';

export type GitPathAction = {
  checkout: Checkout;
  path: string;
  action: 'stage' | 'unstage';
  /** The one hunk changed (git/hunk.ts); none: the whole path. */
  hunk?: number;
};
export type GitCommit = { checkout: Checkout; oid: string; summary: string };
