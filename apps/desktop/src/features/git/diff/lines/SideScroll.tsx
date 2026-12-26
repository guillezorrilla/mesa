import type { DiffRow } from '@mesa/core';
import { useEffect, useRef } from 'react';

/** A line's width in characters: a tab takes up to four, a wide letter two. */
const widthOf = (text: string) => {
  let width = 0;
  for (const char of text) width += char === '\t' ? 4 : (char.codePointAt(0) ?? 0) > 0x2e7f ? 2 : 1;
  return width;
};

/**
 * One scrollbar under a file's lines that do not wrap: it moves every line's text together, both
 * sides alike, and the numbers stay. A sideways swipe over the lines moves it too.
 */
export function SideScroll(props: { rows: readonly DiffRow[]; side: boolean; numbers: boolean }) {
  const bar = useRef<HTMLDivElement>(null);
  const longest = props.rows.reduce(
    (most, { kind, left, right }) =>
      kind === 'meta' ? most : Math.max(most, widthOf(left), widthOf(right)),
    0,
  );
  const number = props.numbers ? 3.25 : 1.25;
  // What a line's cell takes of the whole: half of it side by side, without its number.
  const cell = props.side ? `50% - ${number}rem` : `100% - ${number * 2 + 1.25}rem`;
  useEffect(() => {
    const lines = bar.current?.parentElement;
    const swipe = (event: WheelEvent) => {
      if (bar.current && Math.abs(event.deltaX) > Math.abs(event.deltaY))
        bar.current.scrollLeft += event.deltaX;
    };
    lines?.addEventListener('wheel', swipe, { passive: true });
    return () => lines?.removeEventListener('wheel', swipe);
  }, []);
  return (
    <div
      ref={bar}
      className="sticky bottom-0 -mt-2.5 h-2.5 overflow-x-auto overflow-y-hidden"
      onScroll={({ currentTarget }) =>
        currentTarget.parentElement?.style.setProperty('--shift', `${currentTarget.scrollLeft}px`)
      }
    >
      <div
        className="h-px"
        style={{ width: `calc(100% + max(0px, ${longest}ch + 1.5rem - (${cell})))` }}
      />
    </div>
  );
}
