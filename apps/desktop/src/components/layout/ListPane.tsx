import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';
import { useKeptWidth } from '@/lib/window/useKeptWidth';
import { ResizeHandle } from './ResizeHandle';

const LIST_WIDTH = { min: 220, max: 560, initial: 288, step: 16 };
/** What stays for what is picked in the list, in pixels. */
const PICKED_MIN = 360;

/**
 * The list at the left of a screen or a box, on its own scroll, beside what is picked in it. Its
 * edge resizes it, and each `label` keeps its own width.
 */
export function ListPane(props: {
  label: string;
  /** How wide it starts, in pixels, when its rows need more than most. */
  initial?: number;
  className?: string;
  /** The children stack to the edges and scroll on their own, as under a header that stays. */
  ownScroll?: boolean;
  children: ReactNode;
}) {
  const bounds = { ...LIST_WIDTH, initial: props.initial ?? LIST_WIDTH.initial };
  const [width, setWidth] = useKeptWidth(
    `mesa.${props.label.toLowerCase().replaceAll(' ', '-')}.list.width`,
    bounds,
  );
  return (
    <section
      aria-label={props.label}
      className="relative flex shrink-0 border-r"
      // The cap holds when the window shrinks after a drag.
      style={{ width, maxWidth: `calc(100% - ${PICKED_MIN}px)` }}
    >
      <div
        className={cn(
          'min-w-0 flex-1',
          props.ownScroll
            ? 'flex flex-col overflow-hidden'
            : 'overflow-y-auto p-3 [scrollbar-gutter:stable]',
          props.className,
        )}
      >
        {props.children}
      </div>
      <ResizeHandle
        label={`Resize ${props.label} list`}
        edge="right"
        width={width}
        bounds={bounds}
        keep={PICKED_MIN}
        onWidth={setWidth}
      />
    </section>
  );
}
