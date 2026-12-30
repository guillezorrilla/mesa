import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { useToast } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { joinWindow } from '@/lib/window/side/joinWindow';

/**
 * API Studio's own window: `side` while it is open. One at most, opened by `open` and ended by
 * `bringBack`, which its close button does too. Studio stays in this page's React tree all along, so
 * neither loses or repeats anything.
 */
export function useStudioWindow() {
  const { studioWindow: host } = usePlatform();
  const toast = useToast();
  const [side, setSide] = useState<Window>();
  const leave = useRef<() => void>(undefined);
  /** From a click until the window is there, or gone. */
  const moving = useRef(false);
  const focus = () => void host.focus(false);
  const open = async () => {
    if (side) return focus();
    if (moving.current) return;
    moving.current = true;
    try {
      // First, as a window opens only in the click itself.
      const next = host.open();
      if (!next) throw new Error('macOS opened no window');
      leave.current = await joinWindow(next);
      setSide(next);
      focus();
    } catch (error) {
      void host.close();
      toast(
        `Could not open API Studio in a separate window, so it stays here: ${error instanceof Error ? error.message : String(error)}`,
      );
    }
    moving.current = false;
  };
  const bringBack = async () => {
    if (!side || moving.current) return;
    moving.current = true;
    // Out of its window before that closes.
    flushSync(() => setSide(undefined));
    leave.current?.();
    leave.current = undefined;
    void host.focus(true);
    try {
      await host.close();
    } finally {
      moving.current = false;
    }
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
      if (!leave.current) return;
      leave.current();
      leave.current = undefined;
      void host.close();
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
