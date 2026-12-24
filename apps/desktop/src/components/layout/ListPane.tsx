import type { ReactNode } from 'react';
import { useKeptWidth } from '@/lib/window/useKeptWidth';
import { ResizeHandle } from './ResizeHandle';

const LIST_WIDTH = { min: 220, max: 560, initial: 288, step: 16 };
/** What stays for what is picked in the list, in pixels. */
const PICKED_MIN = 360;

/**
 * The list at a screen's left, on its own scroll, beside what is picked in it. Its edge resizes it,
 * and each `label` keeps its own width.
 */
export function ListPane(props: { label: string; children: ReactNode }) {
  const [width, setWidth] = useKeptWidth(
    `mesa.${props.label.toLowerCase()}.list.width`,
    LIST_WIDTH,
  );
  return (
    <section
      aria-label={props.label}
      className="relative flex shrink-0 border-r"
      // The cap holds when the window shrinks after a drag.
      style={{ width, maxWidth: `calc(100% - ${PICKED_MIN}px)` }}
    >
      <div className="min-w-0 flex-1 overflow-y-auto p-3 [scrollbar-gutter:stable]">
        {props.children}
      </div>
      <ResizeHandle
        label={`Resize ${props.label} list`}
        edge="right"
        width={width}
        bounds={LIST_WIDTH}
        keep={PICKED_MIN}
        onWidth={setWidth}
      />
    </section>
  );
}
