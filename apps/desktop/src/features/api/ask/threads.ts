import type { ApiAskKind, ApiAttachment, ApiRequest } from '@mesa/core/browser';
import { useState } from 'react';
import type { RunsWith } from '@/features/models/modelItems';

/** One question as it was sent, with the context it carried then. */
export type Turn = {
  id: string;
  kind: ApiAskKind;
  question: string;
  /** The whole message, as the agent got it. */
  prompt: string;
  attachments: ApiAttachment[];
  /** Unchanged parts the agent already had in this conversation. */
  reused: ApiAttachment[];
  agentSessionId?: string;
  revision?: string;
  /** When the session's last reply before this question came, so an older one is not its answer. */
  after?: string;
  /** Its answer, kept once a later question replaced it as the session's last. */
  reply?: string;
  /** A correction taken from its answer, and the draft before it. */
  applied?: { before: ApiRequest; after: ApiRequest };
  /** The session its fix task started. */
  fix?: string;
};
/** A Mesa session asked from here; its project and agent stay as it was started. */
export type Conversation = {
  session: string;
  project: string;
  checkout?: string;
  runsWith: RunsWith;
  turns: Turn[];
};
/** What Ask AI holds for one exchange until the studio closes. */
export type Thread = {
  kind: ApiAskKind;
  drafts: Partial<Record<ApiAskKind, string>>;
  /** Removed by the person, so never attached again until they add it back. */
  detached: ('request' | 'response')[];
  /** Unset is the collection's own project. */
  project?: string;
  location?: 'source' | 'main';
  runsWith: RunsWith;
  conversations: Conversation[];
  /** The conversation the next question goes to; unset starts a new session. */
  active?: string;
};
const empty: Thread = {
  kind: 'ask',
  drafts: {},
  detached: [],
  runsWith: { agent: '', model: '' },
  conversations: [],
};
export type Change = (change: (thread: Thread) => Partial<Thread>) => void;

/** A thread per workspace, checkout, request and environment. */
export function useThreads(exchange: (string | undefined)[]) {
  const [threads, setThreads] = useState<Record<string, Thread>>({});
  const key = JSON.stringify(exchange.map((part) => part ?? ''));
  // A session that starts after another request was opened still lands in its own thread.
  const change: Change = (next) =>
    setThreads((all) => {
      const thread = all[key] ?? empty;
      return { ...all, [key]: { ...thread, ...next(thread) } };
    });
  return { thread: threads[key] ?? empty, change };
}

export const changeTurn = (
  thread: Thread,
  session: string,
  turn: string,
  patch: Partial<Turn>,
): Pick<Thread, 'conversations'> => ({
  conversations: thread.conversations.map((each) =>
    each.session === session
      ? { ...each, turns: each.turns.map((t) => (t.id === turn ? { ...t, ...patch } : t)) }
      : each,
  ),
});
