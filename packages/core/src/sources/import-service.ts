import type { SnapshotRow } from './snapshots.js';

/** An imported item as `mesa import list` shows it: its latest snapshot, and its note if any. */
export type ImportListRow = SnapshotRow & { note?: string; selector?: string };
