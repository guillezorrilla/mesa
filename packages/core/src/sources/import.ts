import type { SourceReview } from '../vault/tidy.js';
import type { NotesRun } from './import-notes.js';
import type { ItemSource } from './items.js';

/** One item an import brought in: its snapshot, and the note written for it, if any. */
export type ImportedItem = {
  source: ItemSource;
  id: string;
  title: string;
  url: string;
  snapshot: string;
  note?: string;
};

/** What an import did. */
export type ImportResult = {
  project: string;
  items: ImportedItem[];
  reviews?: SourceReview[];
  /** The Write notes run, absent with notes off: its session, and why it wrote no notes. */
  notes?: NotesRun;
  /** Each changed-only notes batch, when more than one was needed. */
  notesRuns?: NotesRun[];
  /** Notes left as they are, being locked. */
  locked?: string[];
  /** Change-aware refresh audit, absent on ordinary imports. */
  checked?: string[];
  skipped?: string[];
  refreshed?: string[];
  /** Previously failed/unattempted notes retried from existing snapshots. */
  notesRetried?: string[];
};
