import type { Checkout } from '../projects/checkout.js';

export type StashEntry = { ref: string; oid: string; message: string };
export type StashCreated = { checkout: Checkout; created: boolean; oid?: string };
export type StashAction = {
  checkout: Checkout;
  ref: string;
  oid: string;
  action: 'apply' | 'pop' | 'drop';
};
