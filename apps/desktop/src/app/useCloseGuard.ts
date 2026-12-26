import type { Config } from '@mesa/core';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useToast } from '@/components/status/Toast';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import { useRun } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';

/** The backup before Mesa quits: under way, or failed or slow, so Mesa may quit without it. */
export type QuitBackup = 'running' | 'missing';
/** A backup that takes longer no longer keeps the person in the app. */
const SLOW_MS = 15_000;

/**
 * Guards closing the window, which Quit in the app menu does too, once the config has loaded: asks
 * about unsaved files, then when the profile warns before quitting, then takes a backup when it
 * backs up on close. `quitOpen` shows the question, which stays over the app while the backup runs,
 * so nothing is typed that the close would lose; `confirmQuit` and `cancelQuit` answer it.
 */
export function useCloseGuard(
  config: Config | undefined,
  /** Asks about unsaved files before it goes on; undefined while there are none. */
  askFirst?: (go: () => void) => void,
) {
  const { lifecycle } = usePlatform();
  const run = useRun();
  const toast = useToast();
  const { live } = usePlace();
  const [quitOpen, setQuitOpen] = useState(false);
  const [backup, setBackup] = useState<QuitBackup>();
  const approvedClose = useRef(false);
  /** Counts the answers, so a backup that ends after a Cancel closes nothing. */
  const answer = useRef(0);
  const taking = useRef<Promise<unknown>>(undefined);
  const close = async () => {
    approvedClose.current = true;
    try {
      await lifecycle.close();
      setQuitOpen(false);
    } catch (error) {
      toast(
        `Could not close Mesa: ${error instanceof Error ? error.message : String(error)}`,
        'alert',
      );
    }
    approvedClose.current = false;
    setBackup(undefined);
  };
  const finishQuit = async () => {
    const mine = ++answer.current;
    // A machine that is away cannot be asked, and closing the window ends nothing there.
    if (live && config?.application?.backupOnClose && backup !== 'missing') {
      setQuitOpen(true);
      setBackup('running');
      const slow = window.setTimeout(() => {
        if (answer.current === mine) setBackup('missing');
      }, SLOW_MS);
      // One cancelled and asked for again is still the same backup.
      taking.current ??= run('backup.create').finally(() => {
        taking.current = undefined;
      });
      const made = await taking.current;
      window.clearTimeout(slow);
      if (answer.current !== mine) return;
      if (!made) {
        setBackup('missing');
        return;
      }
    }
    await close();
  };
  const asked = useEffectEvent((event: { preventDefault: () => void }) => {
    if (approvedClose.current) return;
    event.preventDefault();
    // The question is on the screen already.
    if (quitOpen) return;
    const go = () => {
      if (config?.application?.warnBeforeQuit ?? true) setQuitOpen(true);
      else void finishQuit();
    };
    if (askFirst) askFirst(go);
    else go();
  });
  const ready = Boolean(config);
  useEffect(() => {
    if (!ready) return;
    let active = true;
    let stop: (() => void) | undefined;
    void lifecycle
      .onCloseRequested((event) => asked(event))
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      });
    return () => {
      active = false;
      stop?.();
    };
  }, [ready, lifecycle]);
  return {
    quitOpen,
    backup,
    confirmQuit: () => void finishQuit(),
    cancelQuit: () => {
      answer.current++;
      setBackup(undefined);
      setQuitOpen(false);
    },
  };
}
