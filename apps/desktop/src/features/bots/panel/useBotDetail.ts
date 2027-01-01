import type { Bot } from '@mesa/core';
import { useState } from 'react';
import { useCommand } from '@/lib/calls/useCommand';

/** The record of `bot` with its note and rules. Renamed, it stays while it is read by its new name. */
export function useBotDetail(bot: Bot) {
  const { name } = bot;
  const read = useCommand('bots.show', { name });
  const [last, setLast] = useState(read.data);
  if (read.data && read.data !== last) setLast(read.data);
  return { ...read, data: read.data ?? (last?.id === bot.id ? { ...last, name } : undefined) };
}
