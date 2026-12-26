import type { Checkout } from '../projects/checkout.js';

export type WorkspaceFile = {
  checkout: Checkout;
  path: string;
  text: string;
  revision: string;
  lines: number;
  targetLine?: number;
  /** Too big to edit (over 2 MB). */
  readOnly?: boolean;
  /** The checkout's last commit, null before its first. */
  head?: string | null;
};
/** `files read --known`: the file, or that it still has the revision the caller holds. */
export type FileLook =
  | (WorkspaceFile & { unchanged?: undefined })
  | (Omit<WorkspaceFile, 'text'> & { unchanged: true });
/** `files read --head`: the file in the last commit, empty when that has none. */
export type FileHead = { checkout: Checkout; path: string; text: string; tracked: boolean };
/** `files open`: where the file opened, and why not in the person's editor when that failed. */
export type FileOpened = {
  checkout: Checkout;
  path: string;
  line?: number;
  in: 'mesa' | 'external';
  opened: boolean;
  error?: string;
};
/** A code editor on this machine, with the `editor.external` that opens a file at its line. */
export type FoundEditor = { id: string; name: string; argv: string[] };
export type FileChange = {
  checkout: Checkout;
  path: string;
  revision?: string;
  action: 'write' | 'create' | 'rename' | 'delete';
  from?: string;
};
