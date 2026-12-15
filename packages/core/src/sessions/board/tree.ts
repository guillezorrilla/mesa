import type { SessionRow } from './rows.js';

/** A board row placed in the session tree: `depth` 0 at the top, 1 for a child, and so on. */
export type TreeRow = SessionRow & { depth: number };
