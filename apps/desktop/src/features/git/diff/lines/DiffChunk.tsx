import { counted } from '@mesa/core/browser';
import { Fragment, useRef } from 'react';
import { useNear } from '@/lib/window/useNear';
import type { LineSlots } from '../GitDiffRows';
import { DiffLine, type LineLook } from './DiffLine';
import { keyOf, type Piece } from './diffPieces';
import { FoldBar } from './FoldBar';
import { type HunkAction, HunkBar } from './HunkBar';

/** A line's height in rem (leading-6), which holds a block's place until it is drawn. */
const LINE = 1.5;

/** The grid's columns: each side's number and text, or both numbers, the sign and the text. */
const columnsOf = ({ side, numbers }: LineLook) => {
  const number = numbers ? '3.25rem' : '1.25rem';
  return side
    ? `${number} minmax(0,1fr) ${number} minmax(0,1fr)`
    : `${numbers ? number : '0'} ${number} 1.25rem minmax(0,1fr)`;
};

/** A block of a diff's lines, drawn once it comes near the screen or holds a line that is `wanted`. */
export function DiffChunk(props: {
  pieces: Piece[];
  first: boolean;
  last: boolean;
  /** Drawn from the start. */
  drawn: boolean;
  wanted: boolean;
  look: LineLook;
  slots?: LineSlots | undefined;
  hunks?: HunkAction | undefined;
  onOpen: (at: string) => void;
  onGap?: ((at: string) => void) | undefined;
}) {
  const { pieces, look, slots, hunks } = props;
  const element = useRef<HTMLDivElement>(null);
  const near = useNear(element, 1200, props.drawn || props.wanted);
  const height = `${pieces.length * LINE}rem`;
  if (!near && !props.wanted) return <div ref={element} style={{ height }} />;
  return (
    // A box of its own: right among the others, each block drawn costs more than the one before.
    <div ref={element}>
      <div
        className="grid [content-visibility:auto]"
        style={{ gridTemplateColumns: columnsOf(look), containIntrinsicSize: `auto ${height}` }}
      >
        {pieces.map((piece, i) => {
          if ('line' in piece) {
            const line = (
              <DiffLine
                key={keyOf(piece.line)}
                line={piece.line}
                change={piece.change}
                look={look}
                slots={slots}
              />
            );
            if (!piece.hunk || !hunks) return line;
            return (
              <Fragment key={keyOf(piece.line)}>
                <HunkBar hunk={piece.hunk} action={hunks} />
                {line}
              </Fragment>
            );
          }
          if ('gap' in piece && !props.onGap)
            return (
              <p
                key={`gap:${piece.at}`}
                className="col-span-full my-1 flex items-center gap-3 border-y border-dashed font-sans text-xs text-muted-foreground"
              >
                <span className="w-12 shrink-0 py-1.5 text-center">...</span>
                {counted(piece.gap, 'unchanged line')} not in this diff
              </p>
            );
          const gap = 'gap' in piece;
          return (
            <FoldBar
              key={`fold:${piece.at}`}
              lines={gap ? piece.gap : piece.fold.length}
              edge={
                props.first && i === 0
                  ? 'top'
                  : props.last && i === pieces.length - 1
                    ? 'bottom'
                    : undefined
              }
              onOpen={() => (gap ? props.onGap?.(piece.at) : props.onOpen(piece.at))}
            />
          );
        })}
      </div>
    </div>
  );
}
