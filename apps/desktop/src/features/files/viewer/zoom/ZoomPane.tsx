import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';
import { useDragPan } from './useDragPan';
import type { Zoom } from './useZoom';

/** What a zoomed sheet scrolls in, in its middle while it is smaller. */
export function ZoomPane(props: {
  zoom: Zoom;
  label: string;
  /** The pointer drags it around, for what has no text to select. */
  drags?: boolean;
  className?: string;
  children: ReactNode;
}) {
  const { scroller, onScroll } = props.zoom;
  const pan = useDragPan(scroller);
  return (
    <section
      ref={scroller}
      aria-label={props.label}
      // biome-ignore lint/a11y/noNoninteractiveTabindex: the arrow keys scroll it.
      tabIndex={0}
      className={cn(
        'grid min-h-0 flex-1 overflow-auto outline-none focus-visible:ring-[3px] focus-visible:ring-ring/80 focus-visible:ring-inset',
        props.drags && 'cursor-grab select-none active:cursor-grabbing',
        props.className,
      )}
      onScroll={onScroll}
      onPointerDown={props.drags ? pan : undefined}
    >
      {props.children}
    </section>
  );
}
