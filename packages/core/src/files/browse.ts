import type { GitChange } from '../git/status.js';
import type { Checkout } from '../projects/checkout.js';

/** What git says of a file, in one word; a renamed or copied file is an added one. */
export type FileStatus = 'modified' | 'added' | 'untracked' | 'deleted' | 'conflicted' | 'ignored';
export type FileEntry = {
  path: string;
  kind: 'directory' | 'file';
  status?: FileStatus;
  /** Git's own row for a changed file. */
  change?: GitChange;
  /** A folder with a change somewhere in it. */
  changed?: true;
  /** A folder that holds one folder and nothing else: where that chain of folders ends. */
  joined?: string;
};
/** The entries of the folders asked for, the checkout's top folder being `''`. */
export type FileListing = {
  checkout: Checkout;
  gitDir: string;
  folders: { path: string; entries: FileEntry[] }[];
};
/** The files whose path holds a text. */
export type FileMatches = {
  checkout: Checkout;
  gitDir: string;
  entries: FileEntry[];
  truncated: boolean;
};
/** What a file is; `bytes` (base64) come with an image that is not too large. */
export type ShownFile = {
  checkout: Checkout;
  path: string;
  kind: 'text' | 'image' | 'binary';
  type: string;
  size: number;
  bytes?: string;
};
export type FileHit = { path: string; line: number; preview: string };
export type FileSearch = {
  checkout: Checkout;
  query: string;
  mode: 'name' | 'content';
  hits: FileHit[];
  truncated: boolean;
};
