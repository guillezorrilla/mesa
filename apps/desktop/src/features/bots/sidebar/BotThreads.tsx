import type { Bot } from '@mesa/core';
import { crewTitle, FINAL_STATES, reportedState, shortAgo } from '@mesa/core/browser';
import { Hash, House, MessageCircle, X } from 'lucide-react';
import type { ReactNode } from 'react';
import { AgentMark } from '@/components/figures/AgentMark';
import { StateIcon } from '@/features/sessions/state/StateIcon';
import { useUnreadContext } from '@/features/sessions/useUnread';
import { usePlace } from '@/lib/place/usePlace';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import type { BotActivity } from '../botActivity';
import { useCloseChats } from '../chats/useCloseChat';
import { UnreadDot } from '../unread/UnreadDot';
import type { BotSession, Bots } from '../useBots';

/** How long a session has run, or ran until it ended. */
const elapsed = (row: BotSession, now: number) =>
  shortAgo(
    row.startedAt,
    FINAL_STATES.has(reportedState(row)) ? Date.parse(row.lastState.at) : now,
  );

/**
 * What the open bot has: its Home chat, its open separate chats, its running and just-finished
 * workers, its Slack threads. On hover an X closes a separate chat and archives or deletes another,
 * but for the Home chat, which Start fresh replaces.
 */
export function BotThreads(props: {
  bot: Bot;
  bots: Bots;
  activity: BotActivity;
  shown?: string;
  onSession: (id: string) => void;
  onArchive?: (id: string) => void;
}) {
  const { bot, bots, activity, shown } = props;
  const { home, chats, workers, threads } = activity;
  const close = useCloseChats();
  const marks = useUnreadContext();
  const now = useNow();
  const { live } = usePlace();
  const line = (row: {
    key: string;
    icon: ReactNode;
    text: string;
    time?: string;
    current?: boolean;
    unread?: boolean;
    onOpen: () => void;
    /** What its X does. */
    ends?: { label: string; run: () => void };
  }) => (
    <li key={row.key} className="group/thread relative">
      <button
        type="button"
        data-testid="bot-thread"
        aria-current={row.current ? 'page' : undefined}
        title={row.text}
        className={cn(
          'flex h-7 w-full min-w-0 items-center gap-2 rounded-md pr-1.5 pl-2 text-left text-xs hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring',
          row.current && 'bg-ring/15 font-medium hover:bg-ring/20',
          row.unread && 'font-bold',
        )}
        onClick={row.onOpen}
      >
        {row.icon}
        <span className="min-w-0 flex-1 truncate">{row.text}</span>
        {row.unread && <UnreadDot label="Unread" />}
        <span
          className={cn(
            'shrink-0 text-[11px] text-muted-foreground tabular-nums',
            row.ends && live && 'group-focus-within/thread:opacity-0 group-hover/thread:opacity-0',
          )}
        >
          {row.time}
        </span>
      </button>
      {/* Over the time, which hides while it shows. */}
      {row.ends && live && (
        <button
          type="button"
          aria-label={`${row.ends.label} ${row.text} (${row.key})`}
          title={row.ends.label}
          className="absolute top-1.5 right-1 rounded p-0.5 text-muted-foreground opacity-0 hover:bg-accent hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring group-focus-within/thread:opacity-100 group-hover/thread:opacity-100"
          onClick={row.ends.run}
        >
          <X aria-hidden className="size-3" />
        </button>
      )}
    </li>
  );
  const archives = (id: string) => ({
    label: 'Archive or delete',
    run: () => props.onArchive?.(id),
  });
  return (
    <ul
      aria-label="Its chats, workers and Slack threads"
      className="mt-0.5 mb-1.5 ml-6 border-l pl-1.5"
    >
      {line({
        key: 'home',
        icon: <House aria-hidden className="size-3.5 shrink-0" />,
        text: 'Home chat',
        time: home && shortAgo(home.lastState.at, now),
        current: home !== undefined && shown === home.id,
        unread: home && marks?.unread(home),
        onOpen: () => void bots.openChat(bot.name),
      })}
      {chats.map((row) =>
        line({
          key: row.id,
          icon: (
            <>
              <StateIcon state={reportedState(row)} />
              <MessageCircle aria-hidden className="size-3.5 shrink-0" />
            </>
          ),
          text: crewTitle(row),
          time: shortAgo(row.lastState.at, now),
          current: shown === row.id,
          unread: marks?.unread(row),
          onOpen: () => props.onSession(row.id),
          ends: { label: 'Close', run: () => void close([row.id]) },
        }),
      )}
      {workers.map((row) =>
        line({
          key: row.id,
          icon: (
            <>
              <StateIcon state={reportedState(row)} />
              <AgentMark agent={row.agent} />
            </>
          ),
          text: crewTitle(row),
          time: elapsed(row, now),
          current: shown === row.id,
          unread: marks?.unread(row),
          onOpen: () => props.onSession(row.id),
          ends: archives(row.id),
        }),
      )}
      {threads.map((row) =>
        line({
          key: row.id,
          icon: (
            <>
              <StateIcon state={reportedState(row)} />
              <Hash aria-hidden className="size-3.5 shrink-0" />
            </>
          ),
          text: crewTitle(row),
          time: shortAgo(row.lastState.at, now),
          current: shown === row.id,
          unread: marks?.unread(row),
          onOpen: () => props.onSession(row.id),
          ends: archives(row.id),
        }),
      )}
    </ul>
  );
}
