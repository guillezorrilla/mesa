import type { RefObject } from 'react';

/** How far a viewer is scrolled, as a share of all it scrolls, so it holds at any zoom. */
export type Place = { x: number; y: number };

/** Where each open file's viewer is scrolled to, for as long as its tab is open. */
export function createPlaces() {
  const places = new Map<string, RefObject<Place | null>>();
  return {
    of: (id: string) => {
      const held = places.get(id) ?? { current: null };
      places.set(id, held);
      return held;
    },
    forget: (id: string) => places.delete(id),
  };
}
