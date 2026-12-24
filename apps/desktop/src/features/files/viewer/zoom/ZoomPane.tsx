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
  const { zoom } = props;
  const pan = useDragPan(zoom.scroller);
  return (
    <section
      ref={zoom.scroller}
      aria-label={props.label}
      // biome-ignore lint/a11y/noNoninteractiveTabindex: the arrow keys scroll it.
      tabIndex={0}
      className={cn(
        'grid min-h-0 flex-1 overflow-auto outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:ring-inset',
        props.drags && 'cursor-grab select-none active:cursor-grabbing',
        props.className,
      )}
      onScroll={zoom.onScroll}
      onPointerDown={props.drags ? pan : undefined}
    >
      {props.children}
    </section>
  );
}
