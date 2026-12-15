import type { Checkout } from '../projects/checkout.js';

/** One aligned row; `oldLine` and `newLine` are the 1-based file lines on each side, when present. */
export type DiffRow = {
  kind: 'meta' | 'context' | 'change';
  left: string;
  right: string;
  oldLine?: number;
  newLine?: number;
};
export type GitDiff = {
  checkout: Checkout;
  staged: boolean;
  path?: string;
  patch: string;
  rows: DiffRow[];
};
