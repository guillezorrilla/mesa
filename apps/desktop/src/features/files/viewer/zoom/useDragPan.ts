import type { PointerEvent, RefObject } from 'react';

/** Starts a drag that moves what `scroller` shows with the pointer, until it is let go. */
export const useDragPan =
  (scroller: RefObject<HTMLElement | null>) =>
  ({ button, pointerId, pointerType }: PointerEvent) => {
    const view = scroller.current;
    // A finger scrolls by itself.
    if (!view || button !== 0 || pointerType === 'touch') return;
    const ended = new AbortController();
    const { signal } = ended;
    view.setPointerCapture(pointerId);
    view.addEventListener(
      'pointermove',
      ({ movementX, movementY }) => view.scrollBy(-movementX, -movementY),
      { signal },
    );
    for (const end of ['pointerup', 'pointercancel'] as const)
      view.addEventListener(end, () => ended.abort(), { signal });
  };
