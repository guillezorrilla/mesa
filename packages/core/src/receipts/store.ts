import type { Receipt } from './schema.js';

/** A receipt as read back: where it is, its frontmatter, and its body's first line. */
export type ReceiptEntry = { path: string; receipt: Receipt; summary: string; body: string };
