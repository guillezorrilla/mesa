import type { Bot, TreeRow } from '@mesa/core';
import { createContext, useContext, useMemo } from 'react';
import { useOptional } from '@/lib/useCommand';
import { useSessionEvents } from '@/lib/useSessionEvents';

/**
 * The profile's bots, read with the sessions' looks, so a bot made or changed from the CLI shows
 * too, and the bot a name or a session belongs to.
 */
export function useBots(sessions: readonly TreeRow[]) {
  // Optional: before a profile exists there is no bot to list, and that is no failure.
  const { data, refresh } = useOptional('bots.list');
  useSessionEvents(() => void refresh());
  // Most looks bring the same bots back; what reads them then stays as it is.
  const text = JSON.stringify(data);
  return useMemo(() => {
    const bots = text === undefined ? undefined : (JSON.parse(text) as Bot[]);
    const named = (name: string | undefined) => bots?.find((bot) => bot.name === name);
    const owner = new Map(sessions.map((row) => [row.id, row.managed ? row.bot : undefined]));
    return {
      bots,
      refresh,
      named,
      /** The bot that session `id` belongs to. */
      ofSession: (id: string | undefined) => named(owner.get(id ?? '')),
    };
  }, [text, sessions, refresh]);
}

export type Bots = ReturnType<typeof useBots>;

/** The app's one read of the bots; none outside the app, where nothing shows a bot. */
export const BotsContext = createContext<Bots | undefined>(undefined);
export const useBotsContext = () => useContext(BotsContext);

/**
 * The sessions the Projects group lists: every one but a bot's, unless that bot shows its own
 * there. Until the bots are read, a bot's sessions wait.
 */
export const projectSessions = (sessions: readonly TreeRow[], bots: readonly Bot[] | undefined) =>
  sessions.filter((row) => {
    if (!row.managed || !row.bot) return true;
    if (!bots) return false;
    const bot = bots.find(({ name }) => name === row.bot);
    return !bot || bot.showInSessions;
  });
