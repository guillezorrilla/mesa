import type { DiffRow, PrDetail } from '@mesa/core';
import { commentPlace } from '@mesa/core/browser';
import type { DiffFile } from '@/features/git/diff/diffFiles';
import { isAt } from '@/features/git/diff/lines/lineRef';
import { nameOf } from '@/lib/text/path';

export type Thread = PrDetail['threads'][number];
/** Where a comment is: a thread's, or a draft's of mine. */
export type Place = Parameters<typeof commentPlace>[0];

/** The line of a file's diff that `place` is on; -1 when the diff does not show it. */
const rowOf = (place: Place, rows: readonly DiffRow[]) =>
  rows.findIndex((row) => row.kind !== 'meta' && isAt(row, { line: place.line, side: place.side }));

/** Whether a comment shows under its line: an outdated one is about code that is gone. */
export const sits = (place: Place & { outdated?: boolean }, rows: readonly DiffRow[]) =>
  !place.outdated && rowOf(place, rows) >= 0;

/** The line to go to for a comment, when the file's diff shows it. */
export const lineIn = (place: Place, rows: readonly DiffRow[]) =>
  place.line !== null && rowOf(place, rows) >= 0
    ? { line: place.line, side: place.side ?? 'new' }
    : undefined;

/**
 * Whether the diff since my review shows `place`: a thread on code that is gone is above its file's
 * lines. The old lines there are the ones I reviewed, not the base's, which a comment's are.
 */
export const isInSince = (place: Place & { outdated?: boolean }, files: readonly DiffFile[]) =>
  files.some(
    ({ path, rows }) =>
      path === place.path && (place.outdated || (place.side !== 'old' && rowOf(place, rows) >= 0)),
  );

/**
 * The threads as the diff shows them: by file, in each the ones on no line first, then by line;
 * those on a file the diff does not have come last.
 */
export function threadOrder(threads: readonly Thread[], files: readonly DiffFile[]): Thread[] {
  const inFiles = files.flatMap((file) =>
    threads
      .filter((thread) => thread.path === file.path)
      .map((thread) => ({ thread, at: sits(thread, file.rows) ? rowOf(thread, file.rows) : -1 }))
      .sort((a, b) => a.at - b.at)
      .map(({ thread }) => thread),
  );
  return [...inFiles, ...threads.filter((thread) => !inFiles.includes(thread))];
}

/** Where a comment is, by its file's name: `cache.ts:42`. */
export const shortPlace = (place: Place) =>
  commentPlace({ ...place, path: place.path && nameOf(place.path) });
