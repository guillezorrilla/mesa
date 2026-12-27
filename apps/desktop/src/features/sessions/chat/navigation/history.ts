import type { ChatItem, SessionChat } from '@mesa/core';
import { useEffect, useEffectEvent, useState } from 'react';
import { type HomeRow, homeRows, runRows } from '@/features/bots/activity/homeRows';
import { useCommandWhen } from '@/lib/calls/useCommand';
import { commandCards } from '../commands/commandCards';
import { mesaPrompt } from '../messages/mesaPrompt';
import type { ChatRead } from '../useChat';

// Read the missing prefix once. Keep the follow (and any requests on it) alive.
export function useHistory(id: string, page: SessionChat | undefined, find: boolean) {
  const [requested, request] = useState(false);
  if (find && page?.more && !requested) request(true);
  const { data, busy, error, refresh } = useCommandWhen(requested, 'sessions.chat', {
    id,
    count: 'all',
  });
  let chat = page;
  if (requested && page?.more && data) {
    const before = prefix(data.messages, page.messages);
    const messages = [...before, ...page.messages];
    const activity = page.activity && [
      ...prefix(data.activity ?? [], page.activity),
      ...page.activity,
    ];
    chat = { ...page, messages, count: messages.length, activity, more: data.more };
  }
  return {
    chat,
    request: () => request(true),
    loading: (requested && !data && !error) || busy,
    error: requested && error,
    refresh,
  };
}

function prefix<T extends { id: string }>(all: T[], latest: T[]) {
  const ids = new Set(latest.map((item) => item.id));
  const end = all.findIndex((item) => ids.has(item.id));
  return end < 0 ? all : all.slice(0, end);
}

export function useRows(read: ChatRead, working: boolean, run?: string) {
  const { chat } = read;
  const messages = chat?.messages ?? [];
  const cards = read.cards ? commandCards(messages) : undefined;
  const all: HomeRow[] = chat?.activity
    ? homeRows(messages, chat.activity, working)
    : messages.map((message) => ({ kind: 'message', message }));
  const scoped = run ? runRows(all, run) : all;
  const missing = Boolean(run && chat?.more && !scoped && !read.loadingOlder && !read.error);
  const older = useEffectEvent(read.older);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a longer page may still precede the run.
  useEffect(() => {
    if (missing) older();
  }, [missing, messages]);
  const rows = (scoped ?? []).filter((r) => r.kind !== 'message' || !cards?.folded.has(r.message));
  return { rows, cards: cards?.cards, missing: !scoped };
}

/** Restore the prompt folded into a run header without reading outside its rows. */
export function runMessages(rows: readonly HomeRow[]): ChatItem[] {
  return rows.flatMap<ChatItem>((row) => {
    if (row.kind === 'message') return [row.message];
    if (row.kind === 'worked') return row.items;
    if (row.kind === 'run' && row.prompt)
      return [
        {
          id: row.promptId ?? row.run.id,
          at: row.run.at,
          text: row.prompt,
          from: 'you',
        },
      ];
    return [];
  });
}

export function rowId(row: HomeRow) {
  switch (row.kind) {
    case 'message':
      return row.message.id;
    case 'worked':
      return row.id;
    case 'run':
      return row.run.id;
    case 'entry':
      return row.entry.id;
  }
}

export type Turn = { id: string; index: number; text: string; prompt: string; reply?: string };

export function turns(rows: HomeRow[]) {
  const result: Turn[] = [];
  let promptId: string | undefined;
  for (const [index, row] of rows.entries()) {
    if (row.kind === 'run') {
      promptId = row.promptId;
      const prompt = row.prompt ?? row.run.rule;
      result.push({ id: row.run.id, index, prompt, text: mesaPrompt(prompt) ?? prompt });
    }
    if (row.kind !== 'message') continue;
    const item = row.message;
    if (item.from === 'command' || (item.from === 'you' && !item.reports)) {
      promptId = item.turnId ?? item.id;
      result.push({
        id: item.id,
        index,
        prompt: item.text,
        text: mesaPrompt(item.text) ?? item.text,
      });
    } else if (item.from === 'agent' && !item.reports) {
      const turn = result.at(-1);
      if (turn && (!item.turnId || item.turnId === promptId)) turn.reply = item.text.slice(0, 180);
    }
  }
  return result;
}

function words(item: ChatItem) {
  if (item.from !== 'steps') return [item.text, item.output];
  return [
    item.text,
    ...item.steps.flatMap((s) => [s.thinking ?? s.line, s.input, s.output, ...(s.hunk ?? [])]),
  ];
}

export function rowText(row: HomeRow) {
  switch (row.kind) {
    case 'message':
      return words(row.message).join('\n');
    case 'worked':
      return row.items.flatMap(words).join('\n');
    case 'run':
      return [row.run.source, row.run.rule, row.run.event, row.prompt].join('\n');
    case 'entry':
      return [row.entry.item.title, row.entry.workerName].join('\n');
  }
}
