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
  /** The letters of the path a filter matched. */
  ranges?: TextRange[];
};
/** Where a part of a text is, `[start, end)` as JavaScript counts. */
export type TextRange = [start: number, end: number];
/** The entries of the folders asked for, the checkout's top folder being `''`. */
export type FileListing = {
  checkout: Checkout;
  gitDir: string;
  folders: { path: string; entries: FileEntry[] }[];
};
/** The files whose path fits a filter, best first. */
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
/** A file `files find` found, with the letters of its path that matched. */
export type FoundFile = { path: string; ranges: TextRange[]; status?: FileStatus };
export type FilesFound = {
  checkout: Checkout;
  query: string;
  /** The line a query like `name:42` names. */
  line?: number;
  hits: FoundFile[];
  truncated: boolean;
};
/** A line `files search` found: `column` (from 1) and `length` are its first match's in the file. */
export type TextHit = {
  line: number;
  column: number;
  length: number;
  /** The line, or the part of a very long one around its match. */
  text: string;
  /** Every match in `text`. */
  ranges: TextRange[];
};
export type FileSearch = {
  checkout: Checkout;
  query: string;
  files: { path: string; hits: TextHit[] }[];
  /** The lines found, and how many of them are not here. */
  total: number;
  cut: number;
};
