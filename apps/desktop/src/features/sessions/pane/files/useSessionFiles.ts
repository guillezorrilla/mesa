import type { TreeRow } from '@mesa/core';
import { useFileTabsOf } from '@/features/files/tabs/useFileTabs';
import { useOpenFile } from '@/features/files/useOpenFile';
import type { PreviewPage } from '@/lib/bridge/platform';
import { useCall } from '@/lib/calls/useCommand';
import { usePlace } from '@/lib/place/usePlace';
import { checkoutOf, projectOf } from '../sidePanels';
import { areaOf } from '../useSidePanel';
import type { SessionFiles } from './sessionFiles';

/** What opens the files of the sessions in `rows`, each from its own worktree. */
export function useSessionFiles(props: {
  rows?: readonly TreeRow[];
  selectedSession?: string;
  onSelectSession?: (id: string) => void;
  onWebLink: (session: string, url: string) => void;
  onPreview: (session: string, page: PreviewPage) => void;
}): SessionFiles {
  const { selectedSession } = props;
  const call = useCall();
  const openFile = useOpenFile();
  const tabsOf = useFileTabsOf();
  const rowOf = (session?: string) => props.rows?.find(({ id }) => id === session);
  const open: SessionFiles['open'] = (session, file, way = {}) => {
    const row = rowOf(session);
    const project = row && projectOf(row);
    if (!project) return;
    const target = { ...file, checkout: checkoutOf(row) };
    void openFile(project, target, way, (here) => {
      void tabsOf(areaOf(session, project)).open(here);
      if (session !== selectedSession) props.onSelectSession?.(session);
    });
  };
  /** The file `text` names in `session`, if it is there. */
  const named = async (session: string, text: string) => {
    const found = await call('files.link', { session, target: text });
    return found.ok ? found.data : undefined;
  };
  const follow: SessionFiles['follow'] = async (text, way, from) => {
    const session = from ?? selectedSession;
    const found = session && (await named(session, text));
    if (!found) return;
    const { path, line } = found;
    // Without a line in the text the file opens where it was left.
    open(session, /:\d+/.test(text) ? { path, line } : { path }, way);
  };
  const web = (url: string) => selectedSession && props.onWebLink(selectedSession, url);
  const { machine } = usePlace();
  const preview = (session: string, path: string) => {
    const row = rowOf(session);
    const project = row && projectOf(row);
    if (project) props.onPreview(session, { machine, project, checkout: checkoutOf(row), path });
  };
  const previewNamed = async (text: string) => {
    const found = selectedSession && (await named(selectedSession, text));
    if (found) preview(selectedSession, found.path);
  };
  return { preview, previewNamed, session: selectedSession, open, follow, web };
}
