import { useEffect, useState } from 'react';
import { isHtml } from '@/features/files/isHtml';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import type { PreviewWants } from '@/lib/bridge/platform';

type Asked = PreviewWants & { answered?: boolean };

/** `all` and `wants`, once: a folder answered is not asked about again, a link is. */
const withAsked = (all: readonly Asked[], wants: PreviewWants) =>
  all.some(
    (each) =>
      each.kind === wants.kind &&
      each.value === wants.value &&
      (!each.answered || wants.kind === 'folder'),
  )
    ? all
    : [...all, wants];

/**
 * What the page of a session's preview does: the page it went on to, and what it asks for. A panel
 * that was hidden hears nothing, so it reads both again when it is back.
 */
export function usePreviewEvents(sessionId: string) {
  const { browser } = usePlatform();
  const [path, setPath] = useState<string>();
  const [asked, setAsked] = useState<readonly Asked[]>([]);
  useEffect(() => {
    let gone = false;
    let stop: (() => void) | undefined;
    const take = (wants: PreviewWants) => setAsked((all) => withAsked(all, wants));
    const goTo = (path: string) => isHtml(path) && setPath(path);
    const listening = Promise.all([
      browser.onWants(({ session, wants }) => session === sessionId && take(wants)),
      browser.onPreviewPage(({ session, path }) => session === sessionId && goTo(path)),
    ]);
    void listening.then((stops) => {
      stop = () => stops.forEach((each) => void each());
      if (gone) return stop();
      browser.previewState(sessionId).then(
        (state) => {
          if (gone) return;
          goTo(state.path);
          for (const value of state.asked) take({ kind: 'folder', value });
        },
        // It is not open yet, and will tell by itself.
        () => undefined,
      );
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, [browser, sessionId]);
  const wants = asked.find(({ answered }) => !answered);
  return {
    /** The page it is on, once it has said. */
    path,
    /** What it asks for, the oldest first. */
    wants,
    /** Lets go of the question shown. */
    answered: () =>
      setAsked((all) => all.map((each) => (each === wants ? { ...each, answered: true } : each))),
  };
}
