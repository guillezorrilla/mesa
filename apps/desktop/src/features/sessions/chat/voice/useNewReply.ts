import type { ChatItem, ChatMessage } from '@mesa/core';
import { useEffect, useEffectEvent, useRef } from 'react';

/** The reply a turn ended with; none while the agent works or the person wrote last. */
export function endReply(messages: readonly ChatItem[], working: boolean): ChatMessage | undefined {
  const last = messages.at(-1);
  return !working && last?.from === 'agent' && !last.streaming ? last : undefined;
}

/** Tells of each reply that ends a turn from now on: those already there when the chat opened are not new. */
export function useNewReply(
  messages: readonly ChatItem[] | undefined,
  working: boolean,
  onReply: (reply: ChatMessage) => void,
) {
  const loaded = messages !== undefined;
  const reply = endReply(messages ?? [], working);
  const id = reply?.id;
  const seen = useRef<string | null>(undefined);
  const tell = useEffectEvent(() => reply && onReply(reply));
  useEffect(() => {
    if (!loaded) return;
    const first = seen.current === undefined;
    if (first) seen.current = id ?? null;
    if (first || !id || id === seen.current) return;
    seen.current = id;
    tell();
  }, [loaded, id]);
}
