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
  /** Transcript message just before a handoff or follow-up, to distinguish repeated questions. */
  after?: string;
  /** A completed answer from the same transcript turn as the submitted prompt. */
  reply?: string;
  /** The context use, in percent, read with its answer: a later drop is a compaction. */
  contextUsed?: number;
  /** Stopped from here, so what the agent had written is no answer. */
  stopped?: boolean;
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

const choices = ['detached', 'project', 'location', 'runsWith'] as const;

/**
 * A thread per exchange of a request: its environment and send. A new exchange starts from the
 * context and agent last chosen for that request, so nothing removed comes back with a new response.
 */
export function useThreads(request: (string | undefined)[], exchange: (string | undefined)[] = []) {
  const [all, setAll] = useState<{
    threads: Record<string, Thread>;
    chosen: Record<string, Partial<Thread>>;
  }>({ threads: {}, chosen: {} });
  const place = JSON.stringify(request.map((part) => part ?? ''));
  const key = JSON.stringify([...request, ...exchange].map((part) => part ?? ''));
  const read = ({ threads, chosen }: typeof all) => threads[key] ?? { ...empty, ...chosen[place] };
  // A session that starts after another request was opened still lands in its own thread.
  const change: Change = (next) =>
    setAll((now) => {
      const thread = read(now);
      const patch = next(thread);
      const picked = choices.filter((name) => name in patch).map((name) => [name, patch[name]]);
      return {
        threads: { ...now.threads, [key]: { ...thread, ...patch } },
        chosen: picked.length
          ? { ...now.chosen, [place]: { ...now.chosen[place], ...Object.fromEntries(picked) } }
          : now.chosen,
      };
    });
  return { thread: read(all), change };
}

/**
 * The newest version of each part agent session `agentSessionId` still has, however many turns ago
 * it read it. A context use that fell, or went away, was compacted: what came before is not relied on.
 */
export function carriedParts(turns: Turn[], agentSessionId?: string, contextUsed?: number) {
  let carried = new Map<ApiAttachment['kind'], ApiAttachment>();
  let used: number | undefined;
  for (const turn of turns) {
    if (turn.agentSessionId && turn.agentSessionId !== agentSessionId) continue;
    for (const part of turn.attachments) carried.set(part.kind, part);
    if (used !== undefined && turn.contextUsed !== undefined && turn.contextUsed < used)
      carried = new Map();
    used = turn.contextUsed ?? used;
  }
  if (used !== undefined && (contextUsed ?? 0) < used) carried = new Map();
  return carried;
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
