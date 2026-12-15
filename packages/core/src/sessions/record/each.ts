import type { ErrorCode } from '../../lib/result.js';

/** One id's outcome in a many-session action: its result, or the error that stopped it. */
export type ItemResult<T> =
  | { id: string; ok: true; result: T }
  | { id: string; ok: false; error: { code: ErrorCode; message: string }; skipped?: true };

export type EachResult<T> = { items: ItemResult<T>[] };
