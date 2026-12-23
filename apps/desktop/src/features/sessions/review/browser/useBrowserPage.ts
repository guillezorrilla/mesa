import { useCallback, useEffect, useRef, useState } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import type { BrowserBounds } from '@/lib/bridge/platform';

/** Where the native view goes: the surface's box in the window. */
function surfaceRect(element: HTMLElement | null): BrowserBounds | undefined {
  const box = element?.getBoundingClientRect();
  return box && { x: box.x, y: box.y, width: box.width, height: box.height };
}

/**
 * The page in a session's native browser: its address, the URL loaded, and the surface the
 * WKWebView is laid over, kept to its bounds. The native view sits over the window, so while the
 * panel is hidden (SidePane hides it when another panel or session is shown) or `covered` by a menu
 * the view is hidden too, and shown again as it was: same page, history and scroll. The
 * pane closes it when the panel goes (sidePanels.tsx). Every navigation
 * clears the page selection first.
 */
export function useBrowserPage({
  sessionId,
  initialUrl,
  covered,
  clearSelection,
  setError,
}: {
  sessionId: string;
  initialUrl?: { url: string };
  covered?: boolean;
  clearSelection: () => Promise<void>;
  setError: (error: string) => void;
}) {
  const platform = usePlatform();
  const surface = useRef<HTMLElement>(null);
  const [address, setAddress] = useState('');
  const [current, setCurrent] = useState('');
  const [opened, setOpened] = useState(false);
  const [busy, setBusy] = useState(false);
  const lastInitialUrl = useRef<typeof initialUrl>(undefined);

  useEffect(() => {
    let unsubscribe: (() => void) | undefined;
    let cancelled = false;
    void platform.browser
      .onLoad((event) => {
        if (event.session !== sessionId) return;
        setCurrent(event.url);
        setAddress(event.url);
        void clearSelection().catch((cause) => setError(String(cause)));
      })
      .then((stop) => {
        if (cancelled) stop();
        else unsubscribe = stop;
      });
    return () => {
      cancelled = true;
      unsubscribe?.();
      void clearSelection().catch(() => undefined);
    };
  }, [clearSelection, platform.browser, sessionId, setError]);

  // Shown with the panel, at the surface's bounds; hidden with it, the page kept loaded.
  useEffect(() => {
    const element = surface.current;
    if (!opened || !element || covered) return;
    const fit = () => {
      const rect = surfaceRect(element);
      if (rect) void platform.browser.bounds(sessionId, rect);
    };
    fit();
    void platform.browser.show(sessionId).catch((cause) => setError(String(cause)));
    const observer = new ResizeObserver(fit);
    observer.observe(element);
    // On the left the pane moves with the sidebar's edge, its own size the same.
    const area = element.closest('aside')?.parentElement;
    if (area) observer.observe(area);
    return () => {
      observer.disconnect();
      void platform.browser.hide(sessionId).catch(() => undefined);
    };
  }, [covered, opened, platform.browser, sessionId, setError]);

  const navigate = useCallback(
    async (url: string) => {
      const rect = surfaceRect(surface.current);
      if (!rect) return;
      setBusy(true);
      setError('');
      try {
        await clearSelection();
        if (opened) await platform.browser.navigate(sessionId, url);
        else {
          await platform.browser.open(sessionId, url, rect);
          // Hidden while it opened (another session selected): the visibility effect shows it later.
          if (surface.current && !surface.current.checkVisibility())
            await platform.browser.hide(sessionId);
          setOpened(true);
        }
      } catch (cause) {
        setError(String(cause));
      } finally {
        setBusy(false);
      }
    },
    [clearSelection, opened, platform.browser, sessionId, setError],
  );
  useEffect(() => {
    if (initialUrl && initialUrl !== lastInitialUrl.current) {
      lastInitialUrl.current = initialUrl;
      setAddress(initialUrl.url);
      void navigate(initialUrl.url);
    }
  }, [initialUrl, navigate]);

  /** Clears the selection, then takes `step` (Back, Forward, Reload). */
  const afterClear = (step: () => Promise<void>) =>
    void clearSelection()
      .then(step)
      .catch((cause) => setError(String(cause)));
  return {
    surface,
    address,
    setAddress,
    current,
    busy,
    navigate,
    back: () => afterClear(() => platform.browser.back(sessionId)),
    forward: () => afterClear(() => platform.browser.forward(sessionId)),
    reload: () => afterClear(() => platform.browser.reload(sessionId)),
  };
}
