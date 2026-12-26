import type { ItemSource } from './items.js';

// An item's snapshots (CONTEXT.md, Import): each fetch is a new raw/<source>/<id>/<time>.md, its
// frontmatter the only record of what a project imported.

/** An imported item as its latest snapshot's frontmatter says it. */
export type SnapshotRow = {
  source: ItemSource;
  id: string;
  url: string;
  title: string;
  /** When it was fetched, YYYY-MM-DDTHH:mm local. */
  fetched: string;
  /** The snapshot's vault path. */
  snapshot: string;
};
