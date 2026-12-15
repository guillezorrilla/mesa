import type { Checkout } from '../projects/checkout.js';

export type FileEntry = { path: string; kind: 'directory' | 'file'; depth: number };
export type FileTree = { checkout: Checkout; entries: FileEntry[]; truncated: boolean };
export type FileHit = { path: string; line: number; preview: string };
export type FileSearch = {
  checkout: Checkout;
  query: string;
  mode: 'name' | 'content';
  hits: FileHit[];
  truncated: boolean;
};
