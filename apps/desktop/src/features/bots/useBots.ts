import type { Bot, TreeRow } from '@mesa/core';
import { exited } from '@mesa/core/browser';
import { createContext, useContext, useMemo, useRef, useState } from 'react';
import { useToast, warningOf } from '@/components/Toast';
import { useOptional, useRun } from '@/lib/useCommand';
import { useSessionEvents } from '@/lib/useSessionEvents';
import type { WorkspaceView } from '@/lib/workspaceView';

/** The bot dialog that is open: a new bot, or one bot's settings or removal, by its name. */
export type BotDialogView = { kind: 'new' } | { kind: 'edit' | 'remove'; name: string };

/** A Mesa session, as the board has it. */
export type BotSession = Extract<TreeRow, { managed: true }>;

/** The Home session of the bot `name`: the one whose agent runs or sleeps, else the newest. */
export function homeOf(name: string, sessions: readonly TreeRow[]) {
  const homes = sessions
    .filter((row): row is BotSession => row.managed && row.home === true && row.bot === name)
    .sort((a, b) => b.startedAt.localeCompare(a.startedAt));
  return homes.find((row) => !exited(row)) ?? homes[0];
}

/**
 * The profile's bots, read with the sessions' looks, so a bot made or changed from the CLI shows
 * too; the bot a name or a session belongs to; the chat with one; and the open bot dialog.
 */
export function useBots(props: {
  sessions: readonly TreeRow[];
  /** The latest navigate: files may have been edited while a Home session opened. */
  navigateLatest: (view: WorkspaceView) => void;
}) {
  const { sessions, navigateLatest } = props;
  const run = useRun();
  const toast = useToast();
  // Optional: before a profile exists there is no bot to list, and that is no failure.
  const { data, error, refresh } = useOptional('bots.list');
  useSessionEvents(() => void refresh());
  const [dialog, setDialog] = useState<BotDialogView>();
  const [starting, setStarting] = useState<readonly string[]>([]);
  // Most looks bring the same bots back; what reads them then stays as it is.
  // Bots that cannot be read are none, so their sessions show under Projects and not nowhere.
  const text = JSON.stringify(data ?? (error ? [] : undefined));
  const bots = useMemo(
    () => (text === undefined ? undefined : (JSON.parse(text) as Bot[])),
    [text],
  );
  const latest = useRef({ sessions, navigateLatest, starting });
  latest.current = { sessions, navigateLatest, starting };
  const act = useMemo(
    () => ({
      /** Shows the bot's Home session, started or woken first when it is not running. */
      openChat: async (name: string) => {
        const home = homeOf(name, latest.current.sessions);
        if (home && !exited(home)) {
          latest.current.navigateLatest({ kind: 'session', id: home.id });
          return;
        }
        if (latest.current.starting.includes(name)) return;
        setStarting((current) => [...current, name]);
        try {
          const opened = await run('bots.chat', { name });
          if (!opened) return;
          const warning = warningOf(opened);
          if (warning) toast(warning.text, warning.tone);
          latest.current.navigateLatest({ kind: 'session', id: opened.id });
        } finally {
          setStarting((current) => current.filter((each) => each !== name));
        }
      },
      openDialog: setDialog,
      refresh,
    }),
    [run, toast, refresh],
  );
  return useMemo(() => {
    const named = (name: string | undefined) => bots?.find((bot) => bot.name === name);
    const owner = new Map(sessions.map((row) => [row.id, row.managed ? row.bot : undefined]));
    return {
      ...act,
      bots,
      sessions,
      /** The bots whose Home session is starting, by name. */
      starting,
      dialog,
      named,
      /** The bot that session `id` belongs to. */
      ofSession: (id: string | undefined) => named(owner.get(id ?? '')),
    };
  }, [act, bots, sessions, starting, dialog]);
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
