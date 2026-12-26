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
/** What a file is; `bytes` (base64) come with one that is drawn and not too large. */
export type ShownFile = {
  checkout: Checkout;
  path: string;
  kind: 'text' | 'image' | 'pdf' | 'audio' | 'video' | 'binary';
  type: string;
  size: number;
  bytes?: string;
  /** Changes when the file on disk is written; none for one in a commit. */
  revision?: string;
  /** Still at the revision that was `known`, so without `bytes`. */
  unchanged?: true;
};
export type TableDelimiter = 'comma' | 'semicolon' | 'tab';
/** A page of the rows of a CSV or TSV file (`files table`), in the order and under the filter asked. */
export type FileTable = {
  checkout: Checkout;
  path: string;
  /** The one asked for, else the one found. */
  delimiter: TableDelimiter;
  /** `width` is the characters of the longest cell; a `numeric` one holds nothing but numbers. */
  columns: { name: string; width: number; numeric: boolean }[];
  /** The rows in the file, and those the filter lets through. */
  total: number;
  matched: number;
  /** Where in those the page starts, from 1. */
  from: number;
  /** `number` is the row's place in the file, from 1. */
  rows: { number: number; cells: string[] }[];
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
