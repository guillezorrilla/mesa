import type { Checkout } from '../projects/checkout.js';

export type WorkspaceFile = {
  checkout: Checkout;
  path: string;
  text: string;
  revision: string;
  lines: number;
  targetLine?: number;
};
export type FileChange = {
  checkout: Checkout;
  path: string;
  revision?: string;
  action: 'write' | 'create' | 'rename' | 'delete';
  from?: string;
};
