import type { Bot, GroupRow, TreeRow } from '@mesa/core';
import { exited } from '@mesa/core/browser';
import { Play } from 'lucide-react';
import { createContext, use, useMemo, useState } from 'react';
import { useToast, warningOf } from '@/components/status/Toast';
import { botsOff } from '@/features/organization/company';
import { useCommand, useOptional, useRun } from '@/lib/calls/useCommand';
import { useSessionEvents } from '@/lib/calls/useSessionEvents';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { botLabel } from './botName';
import type { SettingsPage } from './panel/settings/pages';
import { useBotPlaces } from './places/useBotPlaces';

/** The bot dialog that is open: a new bot, on a template when one was picked, an imported one, several paused, or what one bot, by its name, is asked. */
type BotDialogView =
  | { kind: 'new'; template?: string; project?: string }
  | { kind: 'import' }
  | { kind: 'pause-several' }
  | { kind: 'group' }
  | { kind: 'group-remove'; id: string }
  | { kind: 'team'; project?: string }
  | {
      kind: 'rename' | 'remove' | 'pause' | 'fresh' | 'export' | 'propose' | 'chat' | 'like';
      name: string;
    }
  /** By its id, as it can be renamed there. */
  | { kind: 'settings'; id: string; page?: SettingsPage };

/** A Mesa session, as the board has it. */
export type BotSession = Extract<TreeRow, { managed: true }>;

/** The Home session of the bot `name`: the one whose agent runs or sleeps, else the newest. */
export function homeOf(name: string, sessions: readonly TreeRow[]) {
  const homes = sessions
    .filter((row): row is BotSession => row.managed && row.home === true && row.bot === name)
    .sort((a, b) => b.startedAt.localeCompare(a.startedAt));
  return homes.find((row) => !exited(row)) ?? homes[0];
}

/** The session of each Slack thread the bot `name` answers in, the last used first. */
export function threadsOf(name: string, sessions: readonly TreeRow[]) {
  const newest = new Map<string, BotSession>();
  for (const row of sessions) {
    if (!row.managed || row.bot !== name || !row.slack) continue;
    const key = `${row.slack.channel} ${row.slack.thread}`;
    const other = newest.get(key);
    // A handoff or a resume leaves the one before it with the same thread.
    if (!other || other.startedAt < row.startedAt) newest.set(key, row);
  }
  return [...newest.values()].sort((a, b) => b.lastState.at.localeCompare(a.lastState.at));
}

const handedOff = (row: BotSession) =>
  row.events?.some((event) => event.type === 'handoff' && event.to);

/** The separate chats of the bot `name`, each as the session it goes on in, the last used first. */
export function chatsOf(name: string, sessions: readonly TreeRow[]) {
  const own = sessions.filter(
    (row): row is BotSession =>
      row.managed && row.bot === name && row.botChat === true && !row.botGroup,
  );
  const before = new Set(own.flatMap((row) => [row.handoffFrom, row.resumedFrom]));
  return (
    own
      // The session it goes on in may be archived, so not among these.
      .filter((row) => !before.has(row.id) && !row.resumedBy && !handedOff(row))
      .sort((a, b) => b.lastState.at.localeCompare(a.lastState.at))
  );
}

/** Whether a separate chat is over for now: the person closed it, or it ended. */
export const closedChat = (row: BotSession) => Boolean(row.sleeping?.closed || row.endedAt);

const NONE: readonly Bot[] = [];
const NO_GROUPS: readonly GroupRow[] = [];

/**
 * The profile's bots, read with the sessions' looks, so a bot made or changed from the CLI shows
 * too; the bot a name or a session belongs to; the chat with one; and the open bot dialog.
 */
export function useBots(props: {
  sessions: readonly TreeRow[];
  /** Stable, and always the latest navigate: files may be edited while a Home session opens. */
  navigateLatest: (view: WorkspaceView) => void;
}) {
  const { sessions, navigateLatest } = props;
  const run = useRun();
  const toast = useToast();
  // Optional: before a profile exists there is no bot to list, and that is no failure.
  const { data, error, refresh, mutate } = useOptional('bots.list');
  const grouped = useOptional('bots.groups');
  const groups = grouped.data?.groups ?? NO_GROUPS;
  const refreshGroups = grouped.refresh;
  useSessionEvents(() => void Promise.all([refresh(), refreshGroups()]));
  // Load the local catalog once. Project-specific connection checks can take seconds.
  const catalog = useOptional('bots.templates', {}).data?.templates;
  const config = useCommand('config.get');
  const off = botsOff(config.data);
  const [dialog, setDialog] = useState<BotDialogView>();
  const [settingsAsked, askSettings] = useState<{ name: string; page?: SettingsPage }>();
  const [starting, setStarting] = useState<readonly string[]>([]);
  // Bots that cannot be read are none, so their sessions show under Projects and not nowhere.
  const bots = data ?? (error ? NONE : undefined);
  const places = useBotPlaces(bots ?? NONE, groups, { mutate, refresh }, config);
  // Whose each session is, by the bot's id: after a rename one of the two lists has the other name
  // until it is read again, and the session's panel stays as it is meanwhile.
  const [owners, setOwners] = useState<ReadonlyMap<string, string>>(new Map());
  const owned = new Map<string, string>();
  for (const row of sessions) {
    if (!row.managed || !row.bot) continue;
    const id = bots?.find(({ name }) => name === row.bot)?.id ?? owners.get(row.id);
    if (id) owned.set(row.id, id);
  }
  if (owned.size !== owners.size || [...owned].some(([row, id]) => owners.get(row) !== id))
    setOwners(owned);
  return useMemo(() => {
    const named = (name: string | undefined) => bots?.find((bot) => bot.name === name);
    return {
      bots,
      /** Its groups, each a chat with a few of them. */
      groups,
      catalog,
      /** Where each is in the sidebar. */
      places,
      /** Why there is no new bot and nothing of one starts: the company turned them off. */
      off,
      sessions,
      /** The bots whose Home session is starting, by name. */
      starting,
      dialog,
      named,
      /** The bot that session `id` belongs to. */
      ofSession: (id: string | undefined) => bots?.find((bot) => bot.id === owners.get(id ?? '')),
      /**
       * Shows the bot's Home session, started or woken first when it is not running. Nothing of a
       * paused bot starts: it shows the Home it had, or says what Resume is for.
       */
      openChat: async (name: string) => {
        const home = homeOf(name, sessions);
        const paused = named(name)?.paused !== undefined;
        if (home && (paused || !exited(home))) {
          navigateLatest({ kind: 'session', id: home.id });
          return;
        }
        if (starting.includes(name)) return;
        const start = async () => {
          setStarting((current) => [...current, name]);
          try {
            const opened = await run('bots.chat', { name });
            if (!opened) return;
            const warning = warningOf(opened);
            if (warning) toast(warning.text, warning.tone);
            navigateLatest({ kind: 'session', id: opened.id });
          } finally {
            setStarting((current) => current.filter((each) => each !== name));
          }
        };
        if (!paused) return start();
        toast(`${botLabel(name)} is paused and has no chat yet.`, 'confirmation', {
          label: 'Resume and open its chat',
          icon: Play,
          onFollow: async () => {
            const [resumed] = (await run('bots.resume', { names: [name] }))?.items ?? [];
            await refresh();
            if (resumed?.ok) await start();
            else if (resumed) toast(`${botLabel(name)}: ${resumed.error.message}`);
          },
        });
      },
      openDialog: (view: BotDialogView) =>
        off && ['new', 'import', 'chat', 'like'].includes(view.kind) ? toast(off) : setDialog(view),
      closeDialog: () => setDialog(undefined),
      /** The bot whose settings its panel opens, once its Home shows (useSelfOpening). */
      settingsAsked,
      settingsOpened: () => askSettings(undefined),
      /**
       * Opens the bot's settings in its panel, beside its Home, which is not woken for it; in a
       * dialog for a bot with no Home yet, as starting one would spend the person's plan.
       */
      openSettings: (name: string, page?: SettingsPage) => {
        const home = homeOf(name, sessions);
        const id = named(name)?.id;
        if (!home) return id && setDialog({ kind: 'settings', id, page });
        askSettings({ name, page });
        navigateLatest({ kind: 'session', id: home.id });
      },
      openView: navigateLatest,
      /** Reads the bots and their groups again. */
      refresh: async () => void (await Promise.all([refresh(), refreshGroups()])),
    };
  }, [
    bots,
    groups,
    refreshGroups,
    places,
    owners,
    catalog,
    off,
    sessions,
    starting,
    dialog,
    settingsAsked,
    navigateLatest,
    run,
    toast,
    refresh,
  ]);
}

export type Bots = ReturnType<typeof useBots>;

/** The app's one read of the bots; none outside the app, where nothing shows a bot. */
export const BotsContext = createContext<Bots | undefined>(undefined);
export const useBotsContext = () => use(BotsContext);

/**
 * The sessions the Projects group lists: Ask AI stays in its drawer. A bot's stay out unless that bot shows its own
 * there. Until the bots are read, a bot's sessions wait.
 */
export const projectSessions = (sessions: readonly TreeRow[], bots: readonly Bot[] | undefined) =>
  sessions.filter((row) => {
    if (!row.managed) return true;
    if (row.apiAsk) return false;
    if (!row.bot) return true;
    if (!bots) return false;
    const bot = bots.find(({ name }) => name === row.bot);
    return !bot || bot.showInSessions;
  });
