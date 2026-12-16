import type { Bot } from '@mesa/core';
import { crewTitle, FINAL_STATES, reportedState, shortAgo } from '@mesa/core/browser';
import { Hash, House } from 'lucide-react';
import type { ReactNode } from 'react';
import { StateIcon } from '@/features/sessions/StateIcon';
import { useUnreadContext } from '@/features/sessions/useUnread';
import { AgentMark } from '@/features/usage/AgentLabel';
import { cn } from '@/lib/utils';
import type { BotActivity } from '../botActivity';
import type { BotSession, Bots } from '../useBots';

/** How long a session has run, or ran until it ended. */
const elapsed = (row: BotSession, now: number) =>
  shortAgo(
    row.startedAt,
    FINAL_STATES.has(reportedState(row)) ? Date.parse(row.lastState.at) : now,
  );

/** What the open bot has: its Home chat, its running and just-finished workers, its Slack threads. */
export function BotThreads(props: {
  bot: Bot;
  bots: Bots;
  activity: BotActivity;
  shown?: string;
  onSession: (id: string) => void;
}) {
  const { bot, bots, activity, shown } = props;
  const { home, workers } = activity;
  const marks = useUnreadContext();
  const now = Date.now();
  const line = (row: {
    key: string;
    icon: ReactNode;
    text: string;
    time?: string;
    current?: boolean;
    unread?: boolean;
    inner?: boolean;
    onOpen: () => void;
  }) => (
    <li key={row.key}>
      <button
        type="button"
        data-testid="bot-thread"
        aria-current={row.current ? 'page' : undefined}
        title={row.text}
        className={cn(
          'flex w-full min-w-0 items-center gap-2 rounded py-1 pr-1.5 pl-4 text-left text-xs hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring',
          row.inner && 'pl-8',
          row.current && 'bg-accent font-medium',
          row.unread && 'font-bold',
        )}
        onClick={row.onOpen}
      >
        {row.icon}
        <span className="min-w-0 flex-1 truncate">{row.text}</span>
        <span className="shrink-0 font-mono text-[10px] text-muted-foreground tabular-nums">
          {row.time}
        </span>
      </button>
    </li>
  );
  const openChat = () => void bots.openChat(bot.name);
  return (
    <ul aria-label="Its chat and workers" className="pb-1">
      {line({
        key: 'home',
        icon: <House aria-hidden className="size-3.5 shrink-0" />,
        text: 'Home chat',
        time: home && shortAgo(home.lastState.at, now),
        current: home !== undefined && shown === home.id,
        unread: home && marks?.unread(home),
        onOpen: openChat,
      })}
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
          inner: true,
          onOpen: () => props.onSession(row.id),
        }),
      )}
      {bot.threads?.map((thread) =>
        line({
          key: `${thread.channel} ${thread.at}`,
          icon: <Hash aria-hidden className="size-3.5 shrink-0" />,
          text: `#${thread.channel}: ${thread.text}`,
          time: shortAgo(thread.at, now),
          onOpen: openChat,
        }),
      )}
    </ul>
  );
}
