import type { ApiAskKind, ApiAttachment, ApiRequest } from '@mesa/core/browser';
import { useState } from 'react';
import type { RunsWith } from '@/features/models/modelItems';
import { useAct } from '@/lib/calls/useAct';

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
  /** The last context use read, in percent. */
  contextUsed?: number;
  /** How many turns were asked before the last compaction seen: their context is not relied on. */
  compacted?: number;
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
  /** The parts `session` read: of this exchange, and the request from any exchange of it. */
  const readBy = (session?: string) =>
    Object.entries(all.threads)
      .filter(([name]) => name.startsWith(place.slice(0, -1)))
      .flatMap(([name, { conversations }]) =>
        conversations
          .filter((each) => each.session === session)
          .flatMap((each) => each.turns.flatMap((turn) => turn.attachments))
          .map(({ kind }) => kind)
          .filter((kind) => name === key || kind === 'request'),
      );
  // A modal can replace the drawer while its session is still opening.
  const submission = useAct();
  return { thread: read(all), change, readBy, submission };
}

/** The newest version of each part agent session `agentSessionId` still has, however many turns ago. */
export function carriedParts(conversation?: Conversation, agentSessionId?: string) {
  const turns = conversation?.turns.slice(conversation.compacted ?? 0) ?? [];
  return new Map(
    turns
      .filter((turn) => !turn.agentSessionId || turn.agentSessionId === agentSessionId)
      .flatMap((turn) => turn.attachments)
      .map((part) => [part.kind, part]),
  );
}

/** A context use that fell, or went away, was compacted: only later turns are relied on again. */
export const changeContext = (
  thread: Thread,
  session: string,
  used?: number,
): Pick<Thread, 'conversations'> => ({
  conversations: thread.conversations.map((each) =>
    each.session === session
      ? {
          ...each,
          contextUsed: used,
          compacted: (used ?? 0) < (each.contextUsed ?? 0) ? each.turns.length : each.compacted,
        }
      : each,
  ),
});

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
