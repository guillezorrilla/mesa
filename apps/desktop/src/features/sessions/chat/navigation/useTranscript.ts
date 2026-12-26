import { useState } from 'react';
import type { ChatRead } from '../useChat';
import { useChatScroll } from '../useChatScroll';
import { turns, useHistory, useRows } from './history';
import { useChatFind } from './useChatFind';
import { useChatJump } from './useChatJump';
import { useReadingPosition, useSettledReply } from './useReadingPosition';

/** The transcript window, its reading position and search share one ordered set of rows. */
export function useTranscript(sessionId: string, read: ChatRead, working: boolean, run?: string) {
  const [searching, showFind] = useState(false);
  const history = useHistory(sessionId, read.chat, searching);
  const { chat } = history;
  const transcript = useRows({ ...read, chat }, working, run);
  const announcement = useSettledReply(read.chat?.messages, transcript.rows);
  // The last item's text too: a reply growing on the live stream keeps the view at the bottom.
  const last = chat?.messages.at(-1);
  const newest = `${run}:${chat?.activity?.length}:${last?.id}:${last && 'text' in last ? last.text.length : 0}:${read.sending?.at}`;
  const scroll = useChatScroll(
    { ...read, chat, older: run ? () => {} : read.older },
    newest,
    transcript.rows,
  );
  const find = useChatFind(transcript.rows, scroll.list, scroll.jump, searching, showFind);
  const reveal = useChatJump(scroll.list, transcript.rows, scroll.jump, history.request);
  const divider = useReadingPosition(
    run ? `${sessionId}.${run}` : sessionId,
    transcript.rows,
    scroll.atBottom,
    scroll.first,
  );

  const navigation = {
    turns: turns(transcript.rows),
    first: scroll.first,
    jump: (id: string) => scroll.jump(id, 0),
    searching,
    find,
    loading: history.loading,
    retry: history.error ? () => void history.refresh() : undefined,
  };
  return { chat, transcript, scroll, navigation, announcement, reveal, divider };
}
