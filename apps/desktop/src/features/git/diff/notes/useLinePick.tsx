import { Plus } from 'lucide-react';
import { type KeyboardEvent, useEffect, useEffectEvent, useState } from 'react';
import { cn } from '@/lib/utils';
import type { LineSlots } from '../GitDiffRows';
import type { LineRef } from '../lines/lineRef';

type Side = NonNullable<LineRef['side']>;
/** Lines of one side of a file, from the one picked first to the last, whichever way that went. */
export type LineSpan = { side: Side; from: number; to: number };

/** The first and last line of a span. */
export const endsOf = ({ from, to }: Pick<LineSpan, 'from' | 'to'>) => ({
  first: Math.min(from, to),
  last: Math.max(from, to),
});

/** The + of the line `step` lines from `from`'s, in the order the diff shows them, of its side alone when `same`. */
function lineBeside(from: HTMLElement, step: number, same: boolean) {
  const side = same ? `[data-note-side="${from.dataset.noteSide}"]` : '';
  const all = [
    ...(from
      .closest('[data-testid$="-diff"]')
      ?.querySelectorAll<HTMLElement>(`[data-note-line]${side}`) ?? []),
  ];
  return all[all.indexOf(from) + step];
}

/**
 * Picks lines of a file's diff to write on: a + in the gutter of every line, a click for one, a
 * drag for several; on a focused +, `c` picks it, the arrows move, and Shift with them marks several.
 */
export function useLinePick(options: {
  /** Names a line's +. */
  name: (line: number, side: Side) => string;
  /** What a + says on hover. */
  title: string;
  /** On removed lines too, by their old number. */
  old?: boolean;
  /** Lines being written on, which stay marked. */
  marked?: readonly LineSpan[];
  onPick: (span: LineSpan) => void;
  /** Shift and a click: that line taken into what is being written. Without it, a click like any. */
  onExtend?: (side: Side, line: number) => void;
}): NonNullable<LineSlots['gutter']> {
  const { onPick, onExtend } = options;
  const [drag, setDrag] = useState<LineSpan>();
  // Lines marked from the keyboard (Shift with an arrow), which `c` picks.
  const [mark, setMark] = useState<LineSpan>();
  // Picked where the drag ended, when it ends anywhere.
  const dropped = useEffectEvent(() => {
    if (drag) onPick(drag);
    setDrag(undefined);
  });
  const dragging = Boolean(drag);
  useEffect(() => {
    if (!dragging) return;
    const end = () => dropped();
    window.addEventListener('pointerup', end);
    return () => window.removeEventListener('pointerup', end);
  }, [dragging]);
  // shortcut: a drag re-renders every line it crosses; a range highlight in CSS would spare that if
  // a large diff lags.
  const picking = drag ?? mark;
  const spans = [...(options.marked ?? []), ...(picking ? [picking] : [])];
  const onKey = (side: Side, n: number) => (event: KeyboardEvent<HTMLButtonElement>) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    if (event.key === 'c') {
      event.preventDefault();
      // A mark counts only on the line it ends on: focus moved since by Tab or a click drops it.
      onPick(mark?.side === side && mark.to === n ? mark : { side, from: n, to: n });
      setMark(undefined);
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      const step = event.key === 'ArrowDown' ? 1 : -1;
      const next = lineBeside(event.currentTarget, step, event.shiftKey);
      if (!next) return;
      event.preventDefault();
      next.focus();
      const from = mark?.side === side ? mark.from : n;
      setMark(event.shiftKey ? { side, from, to: Number(next.dataset.noteLine) } : undefined);
    } else if (event.key === 'Escape' && mark) {
      event.stopPropagation();
      setMark(undefined);
    }
  };
  return (line, side) => {
    const n = side === 'old' ? line.oldLine : line.newLine;
    if (n === undefined || (side === 'old' && !options.old)) return null;
    const here: LineSpan = { side, from: n, to: n };
    const isMarked = spans.some((span) => {
      const { first, last } = endsOf(span);
      return span.side === side && n >= first && n <= last;
    });
    return (
      <span
        className={cn(
          'absolute inset-y-0 left-0 flex items-center',
          isMarked && 'right-0 bg-state-working/20',
        )}
        onPointerOver={() =>
          drag && drag.side === side && drag.to !== n && setDrag({ ...drag, to: n })
        }
      >
        <button
          type="button"
          aria-label={options.name(n, side)}
          title={options.title}
          data-note-line={n}
          data-note-side={side}
          onKeyDown={onKey(side, n)}
          className="ml-0.5 grid size-4 place-items-center rounded-sm bg-state-working text-background opacity-0 group-hover/line:opacity-100 focus-visible:opacity-100"
          onPointerDown={(event) => {
            event.preventDefault();
            if (!(event.shiftKey && onExtend)) setDrag(here);
          }}
          // A keyboard press, or a click the drag listener missed: this line, or the drag.
          onClick={(event) => {
            if (event.shiftKey && onExtend) return onExtend(side, n);
            onPick(drag ?? here);
            setDrag(undefined);
          }}
        >
          <Plus aria-hidden className="size-3" />
        </button>
      </span>
    );
  };
}
