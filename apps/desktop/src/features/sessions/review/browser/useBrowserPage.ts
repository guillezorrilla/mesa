import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useNativeView } from './useNativeView';

/**
 * The page in a session's native browser: its address, the URL loaded, and the surface the
 * WKWebView is laid over (useNativeView). Every navigation clears the page selection first.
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
  const [address, setAddress] = useState('');
  const [current, setCurrent] = useState('');
  const [opened, setOpened] = useState(false);
  const [busy, setBusy] = useState(false);
  const { surface, openIn } = useNativeView({ sessionId, opened, covered, setError });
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

  const navigate = async (url: string) => {
    setBusy(true);
    setError('');
    try {
      await clearSelection();
      if (opened) await platform.browser.navigate(sessionId, url);
      else if (await openIn((bounds) => platform.browser.open(sessionId, url, bounds)))
        setOpened(true);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusy(false);
    }
  };
  const start = useEffectEvent((url: string) => {
    setAddress(url);
    void navigate(url);
  });
  useEffect(() => {
    if (initialUrl && initialUrl !== lastInitialUrl.current) {
      lastInitialUrl.current = initialUrl;
      start(initialUrl.url);
    }
  }, [initialUrl]);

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
