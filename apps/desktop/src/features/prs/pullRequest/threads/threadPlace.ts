import type { DiffRow, PrDetail } from '@mesa/core';
import { commentPlace } from '@mesa/core/browser';
import type { DiffFile } from '@/features/git/diff/diffFiles';
import { isAt } from '@/features/git/diff/lines/lineRef';
import { nameOf } from '@/lib/text/path';

export type Thread = PrDetail['threads'][number];
/** Where a comment is; an `outdated` one is about code that is gone, so on no line any more. */
export type Place = Parameters<typeof commentPlace>[0] & { outdated?: boolean };

/** The line of a file's diff that `place` is on; -1 when the diff does not show it. */
const rowOf = (place: Place, rows: readonly DiffRow[]) =>
  rows.findIndex((row) => row.kind !== 'meta' && isAt(row, { line: place.line, side: place.side }));

/** Whether a comment shows under its line. */
export const sits = (place: Place, rows: readonly DiffRow[]) =>
  !place.outdated && rowOf(place, rows) >= 0;

/** The line to go to for a comment, when the file's diff shows it. */
export const lineIn = (place: Place, rows: readonly DiffRow[]) =>
  place.line !== null && sits(place, rows)
    ? { line: place.line, side: place.side ?? 'new' }
    : undefined;

/**
 * Whether the diff since my review shows `place`: a thread on code that is gone is above its file's
 * lines. The old lines there are the ones I reviewed, not the base's, which a comment's are.
 */
export const isInSince = (place: Place, files: readonly DiffFile[]) =>
  files.some(
    ({ path, rows }) =>
      path === place.path && (place.outdated || (place.side !== 'old' && rowOf(place, rows) >= 0)),
  );

/**
 * Threads, or findings, as the diff shows them: by file, in each the ones on no line first, then by line;
 * those on a file the diff does not have come last.
 */
export function diffOrder<T extends Place>(items: readonly T[], files: readonly DiffFile[]): T[] {
  const inFiles = files.flatMap((file) =>
    items
      .filter((item) => item.path === file.path)
      .map((item) => ({ item, at: sits(item, file.rows) ? rowOf(item, file.rows) : -1 }))
      .sort((a, b) => a.at - b.at)
      .map(({ item }) => item),
  );
  return [...inFiles, ...items.filter((item) => !inFiles.includes(item))];
}

/** Where a comment is, by its file's name: `cache.ts:42`. */
export const shortPlace = (place: Place) =>
  commentPlace({ ...place, path: place.path && nameOf(place.path) });

/** Whether the branch moved from `head`, so that the same line may be other code `now`. */
export const hasMoved = (head: string | null | undefined, now: string | undefined) =>
  Boolean(head && now && head !== now);
