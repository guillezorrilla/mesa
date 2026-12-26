import type { TextHit } from '@mesa/core';
import { MarkedText } from '@/components/text/MarkedText';
import { rangesWithin } from '@/lib/text/ranges';
import { type OpenWay, wayOf } from '../useOpenFile';

/** How much of a line shows before its first match, which a slim panel must still have room for. */
const BEFORE = 12;

/** A line that holds what was searched for, its matches marked; a click opens the file there. */
export function SearchHitRow(props: { hit: TextHit; onOpen: (way: OpenWay) => void }) {
  const { line, text, ranges } = props.hit;
  const first = ranges[0]?.[0] ?? 0;
  const indent = Math.min(text.length - text.trimStart().length, first);
  const start = first - indent > BEFORE ? first - BEFORE : indent;
  return (
    <button
      type="button"
      role="treeitem"
      aria-level={2}
      data-file-row
      tabIndex={-1}
      title={text.trim()}
      className="flex w-full items-baseline gap-2 rounded-md py-0.5 pr-2 pl-3 text-left font-mono text-[0.92em] hover:bg-accent/60 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
      onClick={(event) => props.onOpen(wayOf(event))}
    >
      <span className="w-9 shrink-0 text-right text-muted-foreground tabular-nums">{line}</span>
      <span className="truncate whitespace-pre">
        {start > indent && '...'}
        <MarkedText text={text.slice(start)} ranges={rangesWithin(ranges, start)} />
      </span>
    </button>
  );
}
