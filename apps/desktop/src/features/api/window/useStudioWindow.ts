import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { useToast } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import type { StudioWindowHost } from '@/lib/bridge/platform';
import { joinWindow } from '@/lib/window/side/joinWindow';

/** How long its styles, which are on this Mac, have to load. */
const LOADS_WITHIN_MS = 10_000;
/** Why an opening ended when the person, or this hook's end, closed the window: nothing to tell. */
const CLOSED = new Error('closed');

/** Its blank window. Apart from the hook, as the React Compiler skips one that throws in a try. */
function opened(host: StudioWindowHost) {
  const next = host.open();
  if (!next) throw new Error('macOS opened no window');
  return next;
}

/**
 * API Studio's own window: `side` while it is open. One at most, opened by `open` and ended by
 * `bringBack`, which its close button does too. Studio stays in this page's React tree all along, so
 * neither loses or repeats anything.
 */
export function useStudioWindow() {
  const { studioWindow: host } = usePlatform();
  const toast = useToast();
  const [side, setSide] = useState<Window>();
  const leave = useRef<() => Promise<void>>(undefined);
  /** From a click until the window is there, or gone. */
  const moving = useRef(false);
  /** Ends the opening under way. */
  const opening = useRef<AbortController>(undefined);
  const focus = () => void host.focus(false);
  const open = async () => {
    if (moving.current) return;
    moving.current = true;
    const stop = new AbortController();
    opening.current = stop;
    const slow = window.setTimeout(
      () => stop.abort(new Error('its styles did not load')),
      LOADS_WITHIN_MS,
    );
    try {
      // First, as a window opens only in the click itself.
      const next = opened(host);
      const unjoin = await joinWindow(next, stop.signal);
      leave.current = () => {
        leave.current = undefined;
        unjoin();
        return host.close();
      };
      setSide(next);
      focus();
    } catch (error) {
      if (error !== CLOSED)
        toast(
          `Could not open API Studio in a separate window, so it stays here: ${error instanceof Error ? error.message : String(error)}`,
        );
      await host.close().catch(() => {});
    }
    window.clearTimeout(slow);
    opening.current = undefined;
    moving.current = false;
  };
  const bringBack = async () => {
    opening.current?.abort(CLOSED);
    if (!side || moving.current) return;
    moving.current = true;
    // Out of its window before that closes.
    flushSync(() => setSide(undefined));
    void host.focus(true);
    await leave.current?.().finally(() => {
      moving.current = false;
    });
  };
  const closing = useEffectEvent(() => void bringBack());
  useEffect(() => {
    let active = true;
    let stop: (() => void) | undefined;
    void host
      .onClosing(() => closing())
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      });
    return () => {
      active = false;
      stop?.();
      // Another machine's app takes this one's place.
      opening.current?.abort(CLOSED);
      void leave.current?.();
    };
  }, [host]);
  return {
    side,
    focus,
    /** Puts Mesa's own window in front, where a link from Studio opens. */
    focusMain: () => void host.focus(true),
    open: () => void open(),
    bringBack: () => void bringBack(),
  };
}
export type StudioWindow = ReturnType<typeof useStudioWindow>;
