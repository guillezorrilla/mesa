import type { KeyboardEvent, PointerEvent as ReactPointerEvent } from 'react';
import { cn } from '@/lib/utils';
import type { WidthBounds } from '@/lib/window/useKeptWidth';

/**
 * A panel's resizable edge, `right` for one that grows rightwards (the sidebar), `left` for one
 * that grows leftwards (a side panel): dragging it, or Left and Right with it focused, sets the
 * width; a double-click puts the default back. The neighbour's room is the panel's container, or the
 * `data-room` around both. `onWidth` clamps to the bounds. A drag or a step
 * starts from the width the panel (its parent) is drawn at, which a CSS cap can hold below
 * `width`, and with `keep` stops where the panel's neighbour would drop below that many pixels.
 */
export function ResizeHandle(props: {
  label: string;
  edge: 'left' | 'right';
  width: number;
  bounds: WidthBounds;
  /** The pixels the panel's neighbour in its container keeps, however far it is dragged. */
  keep?: number;
  onWidth: (width: number) => void;
}) {
  const { width, onWidth, bounds, keep } = props;
  // Dragging a left edge leftwards widens the panel.
  const sign = props.edge === 'right' ? 1 : -1;
  /** Where a drag, a step or a reset from `handle` starts, and the widest it may go; read once. */
  const measure = (handle: HTMLElement) => {
    const panel = handle.parentElement;
    const room = (panel?.closest('[data-room]') ?? panel?.parentElement)?.clientWidth;
    // No layout (a test) measures nothing: the width as set, and no room limit.
    return {
      from: panel?.offsetWidth || width,
      most: keep !== undefined && room ? room - keep : Infinity,
    };
  };
  const startDrag = (event: ReactPointerEvent<HTMLElement>) => {
    if (event.button !== 0) return;
    event.preventDefault();
    const handle = event.currentTarget;
    // The page it is drawn in, which may be a window of its own.
    const page = handle.ownerDocument;
    const start = event.clientX;
    const { from, most } = measure(handle);
    handle.dataset.dragging = '';
    const move = (moved: PointerEvent) =>
      onWidth(Math.min(most, from + sign * (moved.clientX - start)));
    const stop = () => {
      delete handle.dataset.dragging;
      page.removeEventListener('pointermove', move);
      page.removeEventListener('pointerup', stop);
      page.removeEventListener('pointercancel', stop);
    };
    page.addEventListener('pointermove', move);
    page.addEventListener('pointerup', stop);
    page.addEventListener('pointercancel', stop);
  };
  const step = (event: KeyboardEvent<HTMLElement>) => {
    const direction = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!direction) return;
    event.preventDefault();
    const { from, most } = measure(event.currentTarget);
    onWidth(Math.min(most, from + sign * direction * bounds.step));
  };
  return (
    // biome-ignore lint/a11y/useSemanticElements: a focusable separator is a widget; <hr> cannot take focus or a value.
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={props.label}
      aria-valuenow={width}
      aria-valuemin={bounds.min}
      aria-valuemax={bounds.max}
      tabIndex={0}
      onPointerDown={startDrag}
      onKeyDown={step}
      onDoubleClick={(event) =>
        onWidth(Math.min(measure(event.currentTarget).most, bounds.initial))
      }
      // A 1px line over the panel's border, lit only while hovered, dragged or focused by keyboard.
      className={cn(
        'absolute inset-y-0 z-10 w-2 cursor-col-resize outline-none after:absolute after:inset-y-0 after:left-1/2 after:w-px after:-translate-x-1/2 after:transition-colors hover:after:bg-ring/70 focus-visible:after:bg-ring data-[dragging]:after:bg-ring',
        props.edge === 'right' ? '-right-1' : '-left-1',
      )}
    />
  );
}
