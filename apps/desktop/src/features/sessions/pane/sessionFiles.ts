import type { TreeRow } from '@mesa/core';
import { createContext } from 'react';
import type { FileTarget } from '@/features/files/tabs/tab';
import { useFileTabsOf } from '@/features/files/tabs/useFileTabs';
import { type OpenWay, useOpenFile } from '@/features/files/useOpenFile';
import { useCall } from '@/lib/calls/useCommand';
import { checkoutOf, projectOf } from './sidePanels';
import { areaOf } from './useSidePanel';

/** The two ways to a session's files, each from its own worktree. */
export type SessionFiles = {
  /** The session selected, whose chat shows. */
  session?: string;
  /** Opens a file known by its path, beside its session or in the person's own editor. */
  open: (session: string, file: Omit<FileTarget, 'checkout'>, way?: OpenWay) => void;
  /** Opens the file `text` names in a terminal or a chat; a text that names none does nothing. */
  follow: (text: string, way?: OpenWay, session?: string) => Promise<void>;
  /** Opens a web address where the setting says. */
  web: (url: string) => void;
};

/** None where no session is around: a path is plain text there. */
export const SessionFilesContext = createContext<SessionFiles | undefined>(undefined);

export function useSessionFiles(props: {
  rows?: readonly TreeRow[];
  selectedSession?: string;
  onSelectSession?: (id: string) => void;
  onWebLink: (session: string, url: string) => void;
}): SessionFiles {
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
      if (session !== props.selectedSession) props.onSelectSession?.(session);
    });
  };
  const follow: SessionFiles['follow'] = async (text, way, session = props.selectedSession) => {
    if (!session) return;
    const found = await call('files.link', { session, target: text });
    if (!found.ok) return;
    const { path, line } = found.data;
    // Without a line in the text the file opens where it was left.
    open(session, /:\d+/.test(text) ? { path, line } : { path }, way);
  };
  const { selectedSession } = props;
  const web = (url: string) => selectedSession && props.onWebLink(selectedSession, url);
  return { session: selectedSession, open, follow, web };
}
