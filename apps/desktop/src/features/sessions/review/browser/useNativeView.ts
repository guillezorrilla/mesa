import { useEffect, useRef } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import type { BrowserBounds } from '@/lib/bridge/platform';
import { useModalOpen } from '@/lib/window/useModalOpen';

/** Where the native view goes: the surface's box in the window. */
function surfaceRect(element: HTMLElement | null): BrowserBounds | undefined {
  const box = element?.getBoundingClientRect();
  return box && { x: box.x, y: box.y, width: box.width, height: box.height };
}

/**
 * The surface a session's native view is laid over, kept to its bounds once `opened`. The view sits
 * over the window, so while the panel is hidden (SidePane hides it when another panel or session is
 * shown), `covered` by a menu or under a dialog (Quit asks in one) the view is hidden too, and shown
 * again as it was: same page, history and scroll. The pane closes it when the panel goes (sidePanels.tsx).
 */
export function useNativeView(props: {
  sessionId: string;
  opened: boolean;
  covered?: boolean;
  setError: (error: string) => void;
}) {
  const { sessionId, opened, setError } = props;
  const { browser } = usePlatform();
  const modal = useModalOpen();
  const covered = props.covered || modal;
  const surface = useRef<HTMLElement>(null);
  useEffect(() => {
    const element = surface.current;
    if (!opened || !element || covered) return;
    const fit = () => {
      const rect = surfaceRect(element);
      if (rect) void browser.bounds(sessionId, rect);
    };
    fit();
    void browser.show(sessionId).catch((cause) => setError(String(cause)));
    const observer = new ResizeObserver(fit);
    observer.observe(element);
    // On the left the pane moves with the sidebar's edge, its own size the same.
    const area = element.closest('aside')?.parentElement;
    if (area) observer.observe(area);
    return () => {
      observer.disconnect();
      void browser.hide(sessionId).catch(() => undefined);
    };
  }, [covered, opened, browser, sessionId, setError]);
  return {
    surface,
    /** Opens the view with `make`, given its bounds; false with no surface to lay it over. */
    openIn: async (make: (bounds: BrowserBounds) => Promise<unknown>) => {
      const rect = surfaceRect(surface.current);
      if (!rect) return false;
      await make(rect);
      // Hidden while it opened (another session selected): the visibility effect shows it later.
      if (surface.current && !surface.current.checkVisibility()) await browser.hide(sessionId);
      return true;
    },
  };
}
