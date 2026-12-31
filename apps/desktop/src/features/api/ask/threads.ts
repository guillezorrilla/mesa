import type { ApiAskKind, ApiAttachment, ApiRequest } from '@mesa/core/browser';
import { useState } from 'react';
import type { RunsWith } from '@/features/models/modelItems';
import { useAct } from '@/lib/calls/useAct';
import type { Mode } from './followUps';

/** One question as it was sent, with the context it carried then. */
export type Turn = {
  id: string;
  kind: ApiAskKind;
  exchange?: string;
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
  /** When the agent logged that answer, to tell it from a later turn's. Its logged text is cut. */
  repliedAt?: string;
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
  /** Its number among the request's chats, kept when another is closed. */
  id: number;
  kind: Mode;
  drafts: Partial<Record<Mode, string>>;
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
  id: 1,
  kind: 'ask',
  drafts: {},
  detached: [],
  runsWith: { agent: '', model: '' },
  conversations: [],
};
export type Change = (change: (thread: Thread) => Partial<Thread>) => void;

/** `closed` still says what its sessions read. */
type Chats = { selected: number; tabs: Thread[]; closed?: Thread[] };
type RequestChats = { environments: Record<string, Chats>; defaults: Thread };
function fresh({ project, location, runsWith, detached }: Thread, kind: Mode = 'ask'): Thread {
  return { ...empty, kind, project, location, runsWith, detached };
}

/** Tabs belong to a request in one environment. A send replaces evidence, not the chats. */
export function useThreads(
  request: (string | undefined)[],
  [environment, exchange]: (string | undefined)[] = [],
) {
  const [all, setAll] = useState<Record<string, RequestChats>>({});
  const place = JSON.stringify(request);
  const key = JSON.stringify(environment ?? null);
  const byEnvironment = all[place]?.environments ?? {};
  const initial: Chats = { selected: 0, tabs: [all[place]?.defaults ?? empty] };
  const { selected, tabs } = byEnvironment[key] ?? initial;
  const thread = tabs[selected] ?? empty;
  const update = (next: (chats: Chats) => Chats) =>
    setAll((now) => {
      const environments = now[place]?.environments ?? {};
      const updated = next(environments[key] ?? initial);
      const defaults = fresh(updated.tabs[updated.selected] ?? empty);
      return { ...now, [place]: { defaults, environments: { ...environments, [key]: updated } } };
    });
  // Keep asynchronous results with the tab that submitted the question.
  const change: Change = (next) =>
    update((chats) => ({
      ...chats,
      tabs: chats.tabs.map((tab) => (tab.id === thread.id ? { ...tab, ...next(tab) } : tab)),
    }));
  const addChat = (kind: Mode = 'ask') =>
    update((chats) => ({
      selected: chats.tabs.length,
      tabs: [
        ...chats.tabs,
        { ...fresh(thread, kind), id: Math.max(...chats.tabs.map((tab) => tab.id)) + 1 },
      ],
    }));
  // Its session goes on, and is listed under the sessions asked from here.
  const closeChat = (index: number) =>
    update((chats) => {
      const tabs = chats.tabs.filter((_, i) => i !== index);
      if (!tabs.length) return chats;
      const before = index < chats.selected ? 1 : 0;
      return {
        tabs,
        selected: Math.min(chats.selected - before, tabs.length - 1),
        closed: [...(chats.closed ?? []), ...chats.tabs.filter((_, i) => i === index)],
      };
    });
  const readBy = (session?: string) => {
    const parts = new Set<ApiAttachment['kind']>();
    for (const [env, chats] of Object.entries(byEnvironment)) {
      for (const tab of [...chats.tabs, ...(chats.closed ?? [])]) {
        const chat = tab.conversations.find((each) => each.session === session);
        for (const turn of chat?.turns ?? []) {
          for (const { kind } of turn.attachments) {
            if (kind === 'request' || (env === key && turn.exchange === exchange)) parts.add(kind);
          }
        }
      }
    }
    return [...parts];
  };
  const sessionsHere = new Set(tabs.flatMap((tab) => tab.conversations.map((c) => c.session)));
  const submission = useAct();
  return {
    thread,
    change,
    readBy,
    submission,
    exchange,
    tabs,
    selected,
    sessionsHere,
    addChat,
    closeChat,
    selectChat: (index: number) => update((chats) => ({ ...chats, selected: index })),
    chatKey: JSON.stringify([place, key, thread.id]),
  };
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
