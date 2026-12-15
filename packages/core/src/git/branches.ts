import type { Checkout } from '../projects/checkout.js';

export type GitBranch = {
  name: string;
  oid: string;
  upstream?: string;
  checkedOutAt?: string;
  current: boolean;
};
export type GitBranchAction = {
  checkout: Checkout;
  name: string;
  action: 'create' | 'checkout' | 'delete';
};
