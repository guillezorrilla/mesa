import type { ChatItem, TreeRow } from '@mesa/core';
import { inTurn, queued } from '@mesa/core/browser';
import { useEffect, useEffectEvent } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { type Change, type Conversation, changeContext, changeTurn, type Turn } from './threads';

/**
 * Rows are oldest first. Older transcripts have prompt boundaries but no turn ids. `finishedAt` is
 * when the agent last ended a turn. Outside this one, from its prompt to the next, it proves nothing:
 * the turn was interrupted, or a later one ended.
 */
function answerOf(turn: Turn, messages: ChatItem[], finishedAt: string) {
  const after = turn.after ? messages.findIndex((item) => item.id === turn.after) : -1;
  if (turn.after && after < 0) return;
  let promptId: string | undefined;
  let answer: string | undefined;
  const finished = Date.parse(finishedAt);
  for (const item of messages.slice(after + 1)) {
    if (item.from === 'steps') continue;
    if (item.from !== 'agent') {
      if (promptId) {
        if (!item.at || finished >= Date.parse(item.at)) return;
        break;
      }
      // The initial goal may follow Mesa's standing instructions.
      const text = item.text.trim();
      if (
        item.from === 'you' &&
        (text === turn.prompt.trim() || text.endsWith(`\n${turn.prompt.trim()}`))
      ) {
        if (item.at && finished < Date.parse(item.at)) return;
        promptId = item.turnId ?? item.id;
      }
    } else if (promptId && (!item.turnId || item.turnId === promptId)) {
      answer = item.streaming || item.error || item.footer?.error ? undefined : item.text;
    }
  }
  return answer;
}

/** The board is a refresh signal. Only the matching transcript turn can supply a proposal. */
export function useAnswer(
  active: Conversation | undefined,
  row: TreeRow | undefined,
  change: Change,
) {
  const call = useCall();
  const latest = active?.turns.at(-1);
  const pending = latest?.reply || latest?.stopped ? undefined : latest;
  const session = active?.session;
  const agentSessionId = row?.agentSessionId;
  // Every agent's finished turn logs its reply, so without one nothing has been answered yet.
  const finishedAt = row?.managed ? row.lastReply?.at : undefined;
  const contextUsed = row?.managed ? row.context?.used : undefined;
  const managed = !!row?.managed;
  const observe = useEffectEvent((session: string, used?: number) => {
    change((now) => changeContext(now, session, used));
  });
  useEffect(() => {
    if (session && managed) observe(session, contextUsed);
  }, [session, managed, contextUsed]);
  const signal =
    row?.managed &&
    row.agent === active?.runsWith.agent &&
    (!pending?.agentSessionId || pending.agentSessionId === agentSessionId) &&
    !inTurn(row) &&
    !queued(row)
      ? finishedAt
      : undefined;
  const keep = useEffectEvent((session: string, turn: string, reply: string, repliedAt: string) => {
    change((now) => changeTurn(now, session, turn, { reply, repliedAt, agentSessionId }));
  });
  useEffect(() => {
    if (!session || !pending || !signal) return;
    let current = true;
    void call('sessions.chat', { id: session, count: 20 }).then(async (read) => {
      if (!current || !read.ok) return;
      let messages = read.data.messages;
      if (read.data.more && !messages.some((item) => item.id === pending.after)) {
        const all = await call('sessions.chat', { id: session, count: 'all' });
        if (!current || !all.ok) return;
        messages = all.data.messages;
      }
      const reply = answerOf(pending, messages, signal);
      if (reply) keep(session, pending.id, reply, signal);
    });
    return () => {
      current = false;
    };
  }, [call, session, pending, signal]);
}
