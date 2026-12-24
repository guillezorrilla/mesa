import { FIXED_SHORTCUTS } from '@mesa/core/browser';
import { type RefObject, useEffect, useEffectEvent, useRef } from 'react';
import { pressed } from '@/lib/keyboard/shortcutKeys';
import { STEP } from './useZoom';

/** What WebKit sends for a pinch, where others send a wheel with Control. */
type Pinch = MouseEvent & { scale: number };
/** The most one turn of a wheel zooms by, in its own pixels: a mouse's step is far longer than a pinch's. */
const TURN = 25;

/** Zooms what `scroller` holds by the keys, a pinch, and Control with the wheel. */
export function useZoomInput(props: {
  scroller: RefObject<HTMLElement | null>;
  scale: number;
  zoomTo: (scale: number | undefined, at?: { x: number; y: number }) => void;
}) {
  const { scroller, scale, zoomTo } = props;
  const pinched = useRef(1);
  const onWheel = useEffectEvent((event: WheelEvent) => {
    if (!event.ctrlKey) return;
    event.preventDefault();
    const turned = Math.min(TURN, Math.max(-TURN, event.deltaY));
    zoomTo(scale * Math.exp(-turned / 100), event);
  });
  const onPinchStart = useEffectEvent((event: Event) => {
    event.preventDefault();
    pinched.current = scale;
  });
  const onPinch = useEffectEvent((event: Event) => {
    event.preventDefault();
    const { scale: by, clientX: x, clientY: y } = event as Pinch;
    zoomTo(pinched.current * by, { x, y });
  });
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    // Not while the keyboard is in a terminal, an editor or a message beside the file's area.
    const held = document.activeElement;
    const area = scroller.current?.parentElement?.closest('section');
    if (!area?.contains(held) && held?.closest('textarea, [contenteditable], [role=dialog]'))
      return;
    const next = pressed(event, FIXED_SHORTCUTS.zoomIn)
      ? scale * STEP
      : pressed(event, FIXED_SHORTCUTS.zoomOut)
        ? scale / STEP
        : pressed(event, FIXED_SHORTCUTS.zoomFit)
          ? 'fit'
          : undefined;
    if (!next) return;
    event.preventDefault();
    zoomTo(next === 'fit' ? undefined : next);
  });
  useEffect(() => {
    const view = scroller.current;
    if (!view) return;
    const ended = new AbortController();
    // Not passive, so the page itself does not scroll or zoom as well.
    const own = { signal: ended.signal, passive: false };
    view.addEventListener('wheel', (event) => onWheel(event), own);
    view.addEventListener('gesturestart', (event) => onPinchStart(event), own);
    view.addEventListener('gesturechange', (event) => onPinch(event), own);
    window.addEventListener('keydown', (event) => onKey(event), own);
    return () => ended.abort();
  }, [scroller]);
}
