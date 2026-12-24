import { type RefObject, useLayoutEffect, useRef } from 'react';
import { useKept } from '@/lib/keptValue';
import { useElementSize } from '@/lib/window/useElementSize';
import type { Place } from '../../tabs/places';
import { placeIn, scrollToPlace } from '../scrollPlace';
import { useZoomInput } from './useZoomInput';

export const STEP = 1.25;
const MIN = 0.05;
const MAX = 16;
const within = (scale: number) => Math.min(MAX, Math.max(MIN, scale));

export type Size = { width: number; height: number };
const UNMEASURED: Size = { width: 0, height: 0 };

/** The scale at which all of `size` shows in `box`, never above its own size. */
export const fitWhole = (size: Size, box: Size) =>
  Math.min(1, box.width / size.width, box.height / size.height);

/**
 * How large something is drawn in what it scrolls in: fitted, and again when that is resized, until
 * the person zooms. The buttons, the keys, a pinch and Control with the wheel all zoom, the last two
 * about the cursor. The zoom is kept for each `file`; `place` holds the scroll.
 */
export function useZoom(props: {
  file?: string;
  /** Its size at 100%, once it is known. */
  size: Size | undefined;
  fit: (size: Size, box: Size) => number;
  place?: RefObject<Place | null>;
}) {
  const { size } = props;
  const scroller = useRef<HTMLDivElement>(null);
  const sheet = useRef<HTMLDivElement>(null);
  const box = useElementSize(scroller, UNMEASURED);
  const [kept, keep] = useKept(props.file && `mesa.files.zoom:${props.file}`);
  const free = Number(kept) || undefined;
  const fitted = size?.width && box.width ? within(props.fit(size, box)) : 1;
  const scale = free ?? fitted;
  /** The point of the sheet to hold where it is on the screen, as shares of the sheet. */
  const held = useRef<{ x: number; y: number; across: number; down: number }>(null);
  const ownPlace = useRef<Place>(null);
  const place = props.place ?? ownPlace;

  const zoomTo = (next: number | undefined, at?: { x: number; y: number }) => {
    const drawn = sheet.current?.getBoundingClientRect();
    const seen = scroller.current?.getBoundingClientRect();
    const target = next === undefined ? undefined : within(next);
    if (drawn?.width && seen && (target ?? fitted) !== scale) {
      const { x, y } = at ?? { x: seen.left + seen.width / 2, y: seen.top + seen.height / 2 };
      const across = (x - drawn.left) / drawn.width;
      held.current = { x, y, across, down: (y - drawn.top) / drawn.height };
    }
    keep(target?.toString());
  };
  useZoomInput({ scroller, scale, zoomTo });

  const known = size !== undefined;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new scale, or a size at last, moves it.
  useLayoutEffect(() => {
    const view = scroller.current;
    if (!view || !known) return;
    const point = held.current;
    held.current = null;
    const drawn = sheet.current?.getBoundingClientRect();
    if (point && drawn)
      view.scrollBy(
        drawn.left + point.across * drawn.width - point.x,
        drawn.top + point.down * drawn.height - point.y,
      );
    else if (place.current) scrollToPlace(view, place.current);
  }, [scale, known, place]);

  return {
    /** What it scrolls in, and what is drawn in that. */
    scroller,
    sheet,
    scale,
    fitting: free === undefined,
    zoomTo,
    onScroll: () => {
      if (scroller.current) place.current = placeIn(scroller.current) ?? place.current;
    },
  };
}
export type Zoom = ReturnType<typeof useZoom>;
