import { type RefObject, useLayoutEffect, useRef } from 'react';
import type { Place } from '../tabs/places';

/** How far `view` is scrolled; none while it has no size. */
export const placeIn = (view: HTMLElement): Place | null =>
  view.scrollWidth && view.scrollHeight
    ? { x: view.scrollLeft / view.scrollWidth, y: view.scrollTop / view.scrollHeight }
    : null;

export const scrollToPlace = (view: HTMLElement, { x, y }: Place) =>
  view.scrollTo(x * view.scrollWidth, y * view.scrollHeight);

/** A scroller that starts where `place` says and keeps it. */
export function useScrollPlace(place: RefObject<Place | null>) {
  const scroller = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (scroller.current && place.current) scrollToPlace(scroller.current, place.current);
  }, [place]);
  const keep = () => {
    if (scroller.current) place.current = placeIn(scroller.current) ?? place.current;
  };
  return { scroller, keep };
}
