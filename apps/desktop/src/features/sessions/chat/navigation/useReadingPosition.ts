import type { ChatItem } from '@mesa/core';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import type { HomeRow } from '@/features/bots/activity/homeRows';
import { useProfileKept } from '@/lib/profileKept';
import { useResetState } from '@/lib/useResetState';
import { rowId } from './history';

export function useReadingPosition(
  session: string,
  rows: HomeRow[],
  bottom: boolean,
  first: number,
) {
  const [saved, keep, ready] = useProfileKept<string | null>('chat', session, null);
  const [before, setBefore] = useResetState<string | null | undefined>(undefined, session);
  if (ready && before === undefined && rows.length) setBefore(saved);
  const current = rows[bottom ? rows.length - 1 : first];
  const id = current && rowId(current);
  useEffect(() => {
    if (ready && id && id !== saved) keep(id);
  }, [ready, id, saved, keep]);
  const last = rows.findIndex((row) => rowId(row) === before);
  return last < 0 ? undefined : rows[last + 1];
}

export function useSettledReply(messages: ChatItem[] | undefined, rows: HomeRow[]) {
  const seen = useRef<Set<string> | undefined>(undefined);
  const [announcement, announce] = useState<{ id: string; text: string }>();
  const visible = useEffectEvent((message: ChatItem) =>
    rows.some((row) => row.kind === 'message' && row.message === message),
  );
  useEffect(() => {
    if (!messages) return;
    const initial = !seen.current;
    seen.current ??= new Set();
    const known = seen.current;
    const last = messages.at(-1);
    for (const message of messages) {
      if (message.from !== 'agent' || message.streaming || known.has(message.id)) continue;
      known.add(message.id);
      if (!initial && last === message && visible(message))
        announce({ id: message.id, text: message.text });
    }
  }, [messages]);
  return announcement;
}
