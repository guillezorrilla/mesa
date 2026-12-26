import type { DiffRow } from '@mesa/core';

/** A diff line's number on each side; an added line has no old one, a removed line no new one. */
export type LineNumbers = Pick<DiffRow, 'oldLine' | 'newLine'>;

/** One line of a file, of its old version or, unless said, its new one. */
export type LineRef = { line: number; side?: 'old' | 'new' };

/** Whether `line` is the one `at` names; no line is on none. */
export const isAt = (
  line: LineNumbers,
  at: { line: number | null; side?: LineRef['side'] | null },
) => at.line !== null && (at.side === 'old' ? line.oldLine : line.newLine) === at.line;
