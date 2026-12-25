import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';
import { ResizeHandle } from './ResizeHandle';
import { useKeptEdge } from './useKeptEdge';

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
  const { width, maxWidth, handle } = useKeptEdge({
    name: `mesa.${props.label.toLowerCase().replaceAll(' ', '-')}.list.width`,
    label: `Resize ${props.label} list`,
    edge: 'right',
    bounds: { ...LIST_WIDTH, initial: props.initial ?? LIST_WIDTH.initial },
    keep: PICKED_MIN,
  });
  return (
    <section
      aria-label={props.label}
      className="relative flex shrink-0 border-r bg-panel"
      style={{ width, maxWidth }}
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
      <ResizeHandle {...handle} />
    </section>
  );
}
