import type { ChatItem, ChatMessage, TreeRow } from '@mesa/core';
import { createContext, type RefObject, useEffect, useRef, useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { readKept, useKept, writeKept } from '@/lib/keptValue';
import { usePlace } from '@/lib/place/usePlace';
import type { ChatSubmission } from '../../selected/prompt/useSessionPrompt';
import type { useChatTools } from '../tools/useChatTools';
import type { ChatRead } from '../useChat';

export type Passage = { id: string; text: string };
export type OnForked = (
  id: string,
  edit?: { text: string; form: HTMLFormElement; submission: ChatSubmission },
) => void;
export type Compose = (quote?: Passage, action?: 'ask' | 'continue') => void;

export function storageKey(machine: string | undefined, profile: string | undefined, id: string) {
  return JSON.stringify(['mesa.chat', machine, profile, id]);
}

function points(messages: ChatItem[]) {
  const after = new Map<string, string>();
  const before = new Map<string, string>();
  const prompts = new Map<string, ChatMessage>();
  let prompt: ChatMessage | undefined;
  let previous: string | undefined;
  for (const item of messages) {
    if (item.from === 'you' || item.from === 'command') {
      prompt =
        item.from === 'you' && !item.text.startsWith('[mesa]') && !item.reports ? item : undefined;
      if (prompt && previous) before.set(item.id, previous);
      previous = undefined;
    }
    if (item.from === 'agent' && prompt) prompts.set(item.id, prompt);
    if (item.from === 'agent' && item.forkPoint) {
      after.set(item.id, item.id);
      if (item.turnId) after.set(item.turnId, item.id);
      previous = item.id;
    }
  }
  return { after, before, prompts };
}

export function useMessageActions(
  session: string,
  read: ChatRead,
  scroller: RefObject<HTMLElement | null>,
  row?: TreeRow,
  onForked?: OnForked,
  tools?: ReturnType<typeof useChatTools>,
) {
  const machine = usePlace().machine;
  const profile = read.chat?.profile;
  const key = storageKey(machine, profile, session);
  const [unread, markUnread] = useKept(`${key}.unread`);
  const [saved, save] = useKept(`${key}.pins`);
  const pins: Passage[] = saved ? JSON.parse(saved) : [];
  const [selected, select] = useState<Passage>();
  const insert = useRef<(text: string) => void>(null);
  const compose = useRef<Compose>(null);
  const [edit, setEdit] = useState<ChatMessage>();
  const run = useRun();
  const { act, acting } = useAct();
  const canFork =
    onForked &&
    row?.managed &&
    row.kind === 'interactive' &&
    !row.background &&
    !row.additional?.length &&
    row.view === 'structured' &&
    row.agentSessionId &&
    row.agent !== 'antigravity';
  const messages = read.chat?.messages ?? [];
  const index = points(messages);
  const forks = canFork ? index : undefined;
  const fork = (id: string, change?: { text: string; form: HTMLFormElement }) =>
    void act(async () => {
      const created = await run('chat.fork', { session, id, count: messages.length + 1 });
      if (!created) return;
      setEdit(undefined);
      if (change) {
        const { text } = change;
        const draft = JSON.stringify({ text, files: [], pastes: [] });
        const store = storageKey(machine, profile, created.id);
        writeKept(store, draft);
        onForked?.(created.id, {
          ...change,
          submission: {
            action: 'send',
            message: { text, files: [], id: crypto.randomUUID() },
            mentionText: text,
            accepted: () => {
              if (readKept(store) === draft) writeKept(store, undefined);
            },
          },
        });
      } else onForked?.(created.id);
      return created.warning ? { text: created.warning, tone: 'alert' } : undefined;
    });
  const jump = (id: string, reached?: () => void) =>
    scroller.current?.dispatchEvent(
      new CustomEvent('mesa-chat-jump', { bubbles: true, detail: reached ? { id, reached } : id }),
    );
  useEffect(() => {
    const selection = () => {
      const range = window.getSelection();
      const node = range?.anchorNode;
      const host = node?.parentElement?.closest<HTMLElement>('[data-chat-message]');
      const id = host?.dataset.chatMessage;
      if (
        id &&
        host &&
        range &&
        scroller.current?.contains(host) &&
        host.contains(range.focusNode) &&
        range.toString().trim()
      ) {
        select({ id, text: range.toString() });
      } else if (!document.activeElement?.closest('[data-message-actions],[role=menu]'))
        select(undefined);
    };
    document.addEventListener('selectionchange', selection);
    return () => document.removeEventListener('selectionchange', selection);
  }, [scroller]);
  const pin = (passage: Passage) => {
    const next = pins.some((p) => p.id === passage.id)
      ? pins.filter((p) => p.id !== passage.id)
      : [...pins, { ...passage, text: passage.text.slice(0, 200) }];
    save(next.length ? JSON.stringify(next) : undefined);
  };
  return {
    key,
    tools,
    unread,
    markUnread,
    loading: row?.managed && row.view === 'structured' && !read.chat && !read.error,
    insert,
    compose,
    pins,
    pin,
    jump,
    selected,
    select,
    canRegenerate: (id: string) =>
      Boolean(
        tools?.open &&
          (tools.supported || forks?.before.has(index.prompts.get(id)?.id ?? '')) &&
          index.prompts.has(id),
      ),
    regenerate: (id: string) => {
      const prompt = index.prompts.get(id);
      if (!prompt) return;
      if (forks?.before.has(prompt.id)) setEdit(prompt);
      else {
        tools?.open?.('Side chat', prompt);
        if (!tools?.question) tools?.change('Give an alternative answer to this prompt.');
      }
    },
    forks,
    edit,
    setEdit,
    fork,
    acting,
    live: !row || (row.managed && !row.endedAt),
  };
}
export const MessageContext = createContext<ReturnType<typeof useMessageActions> | null>(null);
