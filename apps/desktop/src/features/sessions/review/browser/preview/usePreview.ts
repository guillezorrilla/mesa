import { useEffect, useState } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import type { PreviewPage, PreviewWants } from '@/lib/bridge/platform';
import { useOptional } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';
import { useNativeView } from '../useNativeView';

/** How often the file is checked against the disk, where the agent works too. */
const CHECK_MS = 2000;

/** An HTML file in the session's native view: loaded again when it changes, and what its page asks for. */
export function usePreview(props: { sessionId: string; page: PreviewPage; covered?: boolean }) {
  const { sessionId, page, covered } = props;
  const { machine, project, checkout, path } = page;
  const { browser } = usePlatform();
  const [error, setError] = useState('');
  /** The revision the view shows. */
  const [loaded, setLoaded] = useState<string>();
  const [asked, setAsked] = useState<readonly PreviewWants[]>([]);
  const file = useOptional('files.preview', { project, checkout, path });
  useEvery(file.refresh, CHECK_MS);
  const { surface, openIn } = useNativeView({
    sessionId,
    opened: loaded !== undefined,
    covered,
    setError,
  });

  useEffect(() => {
    let stop: (() => void) | undefined;
    let gone = false;
    const listening = browser.onWants(({ session, wants }) => {
      if (session !== sessionId) return;
      setAsked((all) =>
        all.some((each) => each.kind === wants.kind && each.value === wants.value)
          ? all
          : [...all, wants],
      );
    });
    void listening.then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, [browser, sessionId]);

  const revision = file.data?.revision;
  useEffect(() => {
    if (!revision || revision === loaded) return;
    const failed = (cause: unknown) => setError(String(cause));
    if (loaded) void browser.reload(sessionId).catch(failed);
    else
      void openIn((bounds) =>
        browser.preview(sessionId, { machine, project, checkout, path }, bounds),
      ).catch(failed);
    setLoaded(revision);
  }, [revision, loaded, browser, sessionId, openIn, machine, project, checkout, path]);

  return {
    surface,
    error: file.error?.message ?? error,
    /** What the page asks for, the oldest first. */
    wants: asked[0],
    /** Lets go of the question shown. */
    answered: () => setAsked((all) => all.slice(1)),
    allow: (folder: string) =>
      void browser.allow(sessionId, folder).catch((cause) => setError(String(cause))),
    reload: () => {
      setError('');
      void browser.reload(sessionId).catch((cause) => setError(String(cause)));
    },
    close: () => void browser.close(sessionId).catch(() => undefined),
  };
}
