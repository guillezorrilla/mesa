import type { DiffRow, HunkPick } from '@mesa/core';
import { hunkStarts } from './hunkStarts';
import type { LineNumbers } from './lineRef';

/** Unchanged lines kept open on each side of a change; longer runs fold. */
const CONTEXT = 3;

/** A line both sides show; `pair` is the other side's text, where an inline change split the two. */
export type Line = DiffRow & { kind: 'context' | 'change'; pair?: string };
type LinePiece = {
  line: Line;
  /** The first line of a change carries its place among the file's changes, for next and previous. */
  change?: number;
  /** The first line of a hunk carries it, when hunks were asked for. */
  hunk?: Required<HunkPick>;
};
/** Lines not shown: `fold` are here, a `gap` the patch left out. `at` names the first of them. */
export type Piece = LinePiece | { fold: Line[]; at: string } | { gap: number; at: string };

/** Each side's line number appears once per file, so the pair keys a row. */
export const keyOf = (line: LineNumbers) => `${line.oldLine ?? ''}:${line.newLine ?? ''}`;

const linesOf = (rows: readonly DiffRow[]) =>
  rows.filter((row): row is Line => row.kind !== 'meta');

/** How many changes a file's diff has: runs of changed lines with none unchanged between. */
export const changeCount = (rows: readonly DiffRow[]) =>
  linesOf(rows).filter((line, i, all) => line.kind === 'change' && all[i - 1]?.kind !== 'change')
    .length;

/** Inline reads a change block as all of its removed lines, then all of its added ones. */
function unified(lines: Line[]): Line[] {
  const out: Line[] = [];
  for (let i = 0; i < lines.length; ) {
    if (lines[i]?.kind !== 'change') {
      out.push(lines[i++] as Line);
      continue;
    }
    const block: Line[] = [];
    while (lines[i]?.kind === 'change') block.push(lines[i++] as Line);
    for (const { oldLine, newLine, left, right } of block)
      if (oldLine !== undefined)
        out.push({
          kind: 'change',
          left,
          right: '',
          oldLine,
          ...(newLine === undefined ? {} : { pair: right }),
        });
    for (const { oldLine, newLine, left, right } of block)
      if (newLine !== undefined)
        out.push({
          kind: 'change',
          left: '',
          right,
          newLine,
          ...(oldLine === undefined ? {} : { pair: left }),
        });
  }
  return out;
}

/** Which lines are within CONTEXT of a change, or held open. */
function nearChange(lines: Line[], held?: (line: LineNumbers) => boolean) {
  const near = lines.map((line) => Boolean(held?.(line)));
  lines.forEach((line, i) => {
    if (line.kind !== 'change') return;
    for (let at = Math.max(0, i - CONTEXT); at <= i + CONTEXT && at < near.length; at++)
      near[at] = true;
  });
  return near;
}

/**
 * Lines near a change, with each longer unchanged run as one fold, and a gap where the patch
 * skips lines between its hunks (a diff without `--full` holds only the lines near each change).
 */
function folded(lines: Line[], held?: (line: LineNumbers) => boolean): Piece[] {
  const near = nearChange(lines, held);
  const out: Piece[] = [];
  let changes = 0;
  let lastOld = 0;
  let lastNew = 0;
  lines.forEach((line, i) => {
    const skipped = Math.max(
      line.oldLine === undefined ? 0 : line.oldLine - lastOld - 1,
      line.newLine === undefined ? 0 : line.newLine - lastNew - 1,
    );
    if (skipped > 0) {
      out.push({ gap: skipped, at: keyOf({ oldLine: lastOld + 1, newLine: lastNew + 1 }) });
      // Skipped lines are unchanged, so both sides move past them: an inline removal and its
      // addition, each one-sided, report the same gap once.
      lastOld += skipped;
      lastNew += skipped;
    }
    lastOld = line.oldLine ?? lastOld;
    lastNew = line.newLine ?? lastNew;
    const last = out.at(-1);
    if (near[i]) {
      const first = line.kind === 'change' && lines[i - 1]?.kind !== 'change';
      out.push(first ? { line, change: changes++ } : { line });
    } else if (last && 'fold' in last) last.fold.push(line);
    else out.push({ fold: [line], at: keyOf(line) });
  });
  return out;
}

/** One file's rows as the diff shows them: folds in `open` (or all of them) show their lines. */
export function diffPieces(
  rows: readonly DiffRow[],
  options: {
    side: boolean;
    open: ReadonlySet<string> | 'all';
    held?: (line: LineNumbers) => boolean;
    hunks: boolean;
  },
): Piece[] {
  const lines = linesOf(rows);
  const pieces = folded(options.side ? lines : unified(lines), options.held);
  // Counted before a fold opens: an open one still parts two of Git's hunks.
  const starts = options.hunks ? hunkStarts(pieces) : undefined;
  return pieces.flatMap((piece, i): Piece[] => {
    if ('fold' in piece && (options.open === 'all' || options.open.has(piece.at)))
      return piece.fold.map((line) => ({ line }));
    const hunk = starts?.get(i);
    return [hunk && 'line' in piece ? { ...piece, hunk } : piece];
  });
}
