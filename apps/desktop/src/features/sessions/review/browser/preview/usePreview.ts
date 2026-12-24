import { useEffect, useState } from 'react';
import { usePlatform } from '@/lib/bridge/MesaRoot';
import type { PreviewPage } from '@/lib/bridge/platform';
import { useOptional } from '@/lib/calls/useCommand';
import { useEvery } from '@/lib/time/useEvery';
import { useNativeView } from '../useNativeView';
import { usePreviewEvents } from './usePreviewEvents';

/** How often the file is checked against the disk, where the agent works too. */
const CHECK_MS = 2000;

/** An HTML file in the session's native view: loaded again when it changes, and what its page asks for. */
export function usePreview(props: { sessionId: string; page: PreviewPage; covered?: boolean }) {
  const { sessionId, page, covered } = props;
  const { machine, project, checkout } = page;
  const { browser } = usePlatform();
  const [error, setError] = useState('');
  /** The page the view shows, as it was read. */
  const [loaded, setLoaded] = useState<{ path: string; revision: string }>();
  const { path: wentTo, wants, answered } = usePreviewEvents(sessionId);
  const path = wentTo ?? page.path;
  const file = useOptional('files.preview', { project, checkout, path });
  useEvery(file.refresh, CHECK_MS);
  const { surface, openIn } = useNativeView({
    sessionId,
    opened: loaded !== undefined,
    covered,
    setError,
  });

  useEffect(() => {
    const found = file.data;
    // Of the page before, while the one it went on to is read.
    if (!found || found.path !== path) return;
    const same = loaded?.path === path;
    if (same && loaded.revision === found.revision) return;
    const failed = (cause: unknown) => setError(String(cause));
    if (same) void browser.reload(sessionId).catch(failed);
    else if (!loaded)
      void openIn((bounds) =>
        browser.preview(sessionId, { machine, project, checkout, path }, bounds),
      ).catch(failed);
    setLoaded({ path, revision: found.revision });
  }, [file.data, loaded, browser, sessionId, openIn, machine, project, checkout, path]);

  const failed = (cause: unknown) => setError(String(cause));
  return {
    surface,
    error: file.error?.message ?? error,
    path,
    wants,
    answered,
    /** Back to the page before, when a link led on. */
    back: path === page.path ? undefined : () => void browser.back(sessionId).catch(failed),
    allow: (folder: string) => void browser.allow(sessionId, folder).catch(failed),
    reload: () => {
      setError('');
      void browser.reload(sessionId).catch(failed);
    },
    close: () => void browser.close(sessionId).catch(() => undefined),
  };
}
