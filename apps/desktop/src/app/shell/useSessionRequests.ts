import { useState } from 'react';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import type { SessionRequest } from '../WorkspaceMain';

/** The request after `last`, on `ids`. */
const next = (ids: string[]) => (last?: SessionRequest) => ({ count: (last?.count ?? 0) + 1, ids });

/** What the sidebar and the palette ask the Sessions screen to do, once for each new request. */
export function useSessionRequests(navigate: (view: WorkspaceView) => void) {
  const [archiveSessionRequest, setArchive] = useState<SessionRequest>();
  const [dependencySessionRequest, setDependency] = useState<SessionRequest>();
  const [shareSessionRequest, setShare] = useState<SessionRequest>();
  const [promptInsertRequest, insertPrompt] = useState<{ session: string; text: string }>();
  const [findFileRequest, setFindFile] = useState<object>();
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
      findFileRequest,
    },
    archiveSession: on(setArchive),
    archiveSessions: (ids: string[]) => setArchive(next(ids)),
    dependencySession: on(setDependency),
    shareSession: on(setShare),
    insertPrompt,
    findFile: () => setFindFile({}),
  };
}

export type SessionRequests = ReturnType<typeof useSessionRequests>;
