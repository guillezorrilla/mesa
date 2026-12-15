import type { Override } from '../decisions/guardrail.js';
import type { Checkout } from '../projects/checkout.js';

export type GitTracking = { checkout: Checkout; branch: string; remote: string; upstream: string };
export type GitSync = GitTracking & {
  action: 'push' | 'pull';
  before: string;
  after: string;
  output: string;
  override?: Override;
};
