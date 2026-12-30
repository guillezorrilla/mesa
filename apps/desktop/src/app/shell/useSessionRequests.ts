import { useState } from 'react';
import type { FileRequest } from '@/features/files/quick/useQuickOpen';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import type { SessionRequest } from '../WorkspaceMain';

/** The request after `last`, on `ids`. */
const next = (ids: string[]) => (last?: SessionRequest) => ({ count: (last?.count ?? 0) + 1, ids });

/** What the sidebar and the palette ask the main pane to do, once for each new request. */
export function useSessionRequests(navigate: (view: WorkspaceView) => void) {
  const [archiveSessionRequest, setArchive] = useState<SessionRequest>();
  const [dependencySessionRequest, setDependency] = useState<SessionRequest>();
  const [shareSessionRequest, setShare] = useState<SessionRequest>();
  const [promptInsertRequest, insertPrompt] = useState<{ session: string; text: string }>();
  const [fileRequest, askFile] = useState<FileRequest>();
  /** Shows session `id`, then asks on it. */
  const on = (ask: typeof setArchive) => (id: string) => {
    navigate({ kind: 'session', id });
    ask(next([id]));
  };
  return {
    /** The latest of each, as the main pane takes them. */
    asked: {
      archiveSessionRequest,
      dependencySessionRequest,
      shareSessionRequest,
      promptInsertRequest,
      fileRequest,
    },
    // Archive asks where the person is: showing the session would leave their view, and wake a sleeping one.
    archiveSession: (id: string) => setArchive(next([id])),
    archiveSessions: (ids: string[]) => setArchive(next(ids)),
    dependencySession: on(setDependency),
    shareSession: on(setShare),
    insertPrompt,
    /** Of the files in view, a session's or a project's. */
    askFile,
  };
}

export type SessionRequests = ReturnType<typeof useSessionRequests>;
