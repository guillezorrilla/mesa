import type { DiffRow } from '@mesa/core';
import { type ReactNode, useRef } from 'react';
import { useToggleSet } from '@/lib/useToggleSet';
import { useNear } from '@/lib/window/useNear';
import { DiffChunk } from './lines/DiffChunk';
import type { LineLook } from './lines/DiffLine';
import { diffPieces, type Piece } from './lines/diffPieces';
import type { HunkAction } from './lines/HunkBar';
import { isAt, type LineNumbers, type LineRef } from './lines/lineRef';
import { SideScroll } from './lines/SideScroll';
import { tooLong, useDiffColours } from './lines/useDiffColours';
import { DEFAULT_LOOK, type DiffLook } from './look/diffLook';

/** How a diff's rows are laid out. */
export type DiffLayout = 'inline' | 'side-by-side';

/**
 * What a caller adds to each line, named by its numbers: a control in the number gutter of one of
 * its sides, shown on hover, and what shows under it. A line that is `held` never folds.
 */
export type LineSlots = {
  gutter?: (line: LineNumbers, side: 'old' | 'new') => ReactNode;
  below: (line: LineNumbers) => ReactNode;
  held: (line: LineNumbers) => boolean;
};

/** A line to have drawn now, however far off it is: a change by its place, or a line by its number. */
export type Wanted = { change?: number; line?: LineRef };

/** Lines drawn as one block, which the browser skips while it is off screen. */
const CHUNK = 10;
/** Diffs up to this many lines are drawn at once; what is past it, when it comes near. */
const AT_ONCE = 800;

const has = (pieces: readonly Piece[], wanted: Wanted | undefined) =>
  wanted !== undefined &&
  pieces.some(
    (piece) =>
      'line' in piece &&
      (wanted.change === undefined
        ? wanted.line !== undefined && isAt(piece.line, wanted.line)
        : piece.change === wanted.change),
  );

/**
 * Side-by-side or inline rows of one file's diff, unchanged runs folded. With its `path` the lines
 * are coloured by its language, from when they come near the screen; a long diff is drawn block by
 * block the same way.
 */
export function GitDiffRows(props: {
  rows: DiffRow[];
  layout: DiffLayout;
  /** The profile's diff text size in px. */
  fontSize: number;
  slots?: LineSlots;
  /** A diff of the index: a band above each hunk that stages or unstages it alone. */
  hunks?: HunkAction;
  path?: string;
  look?: DiffLook;
  /** The lines drawn above it in the same scroller, which count towards those drawn at once. */
  above?: number;
  wanted?: Wanted;
  /** Reads the lines the patch left out, which then open where they were asked for. */
  onWhole?: () => void;
}) {
  const { rows, slots, hunks, look = DEFAULT_LOOK, above = 0, onWhole } = props;
  const element = useRef<HTMLDivElement>(null);
  const near = useNear(element, 600);
  const colours = useDiffColours(props.path, rows, near);
  const [open, toggle] = useToggleSet();
  const side = props.layout === 'side-by-side';
  const pieces = diffPieces(rows, {
    side,
    open: look.collapse ? open : 'all',
    held: slots?.held,
    hunks: Boolean(hunks),
  });
  const notes = rows.filter(
    (row) =>
      row.kind === 'meta' &&
      !/^(diff |index |--- |\+\+\+ |@@|new file |deleted file )/.test(row.left),
  );
  const line: LineLook = {
    side,
    wrap: look.wrap,
    numbers: look.numbers,
    whitespace: look.whitespace,
    colours,
  };
  const chunks = Array.from({ length: Math.ceil(pieces.length / CHUNK) }, (_, i) =>
    pieces.slice(i * CHUNK, (i + 1) * CHUNK),
  );
  return (
    <div
      ref={element}
      data-testid={side ? 'git-side-diff' : 'git-inline-diff'}
      style={{ fontSize: props.fontSize }}
      className="font-mono leading-6 [tab-size:4]"
    >
      {props.path !== undefined && tooLong(rows) && (
        <p className="px-3 py-1 font-sans text-xs text-muted-foreground">
          Over 20,000 lines, so its code is not coloured.
        </p>
      )}
      {notes.map((row, index) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: Diff lines are immutable text with no child state.
        <p key={index} className="px-3 py-1 text-muted-foreground">
          {row.left}
        </p>
      ))}
      {chunks.map((chunk, i) => (
        <DiffChunk
          // biome-ignore lint/suspicious/noArrayIndexKey: the blocks of one list, by their place.
          key={i}
          pieces={chunk}
          first={i === 0}
          last={i === chunks.length - 1}
          drawn={above + i * CHUNK < AT_ONCE}
          wanted={has(chunk, props.wanted)}
          look={line}
          slots={slots}
          hunks={hunks}
          onOpen={toggle}
          onGap={
            onWhole &&
            ((at) => {
              toggle(at);
              onWhole();
            })
          }
        />
      ))}
      {!look.wrap && <SideScroll rows={rows} side={side} numbers={look.numbers} />}
    </div>
  );
}
