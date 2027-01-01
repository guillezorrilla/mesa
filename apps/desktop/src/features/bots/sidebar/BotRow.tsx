import type { Bot } from '@mesa/core';
import { shortAgo } from '@mesa/core/browser';
import { BellOff, ChevronDown, ChevronRight, Pin } from 'lucide-react';
import { SortableCard } from '@/components/lists/SortableCards';
import { Spinner } from '@/components/status/Spinner';
import { Kbd } from '@/components/text/Kbd';
import { StartingSessions } from '@/features/sessions/start/StartingSessions';
import { useKept } from '@/lib/keptValue';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { BotAvatar } from '../avatar/BotAvatar';
import type { BotActivity, BotState } from '../botActivity';
import { botLabel } from '../botName';
import { useBotUnread } from '../unread/useBotUnread';
import type { Bots } from '../useBots';
import { BotContextMenu } from './BotContextMenu';
import { BotHoverCard } from './BotHoverCard';
import { BotMenu } from './BotMenu';
import { BotThreads } from './BotThreads';

const LINE: Record<BotState, string> = {
  'needs-you': 'text-state-waiting',
  working: 'text-state-working',
  failed: 'text-state-failed',
  paused: 'text-muted-foreground',
  idle: 'text-muted-foreground',
};

/**
 * One bot in two lines: its animal with its state, its name (bold with something unread, and a dot
 * on the animal while folded) and what it is doing, then how long ago that was or its workers at
 * work, or its key's number while that key's modifiers are held. A muted or pinned one has a mark,
 * and a pinned one with `onMove` drags or moves with Option+Arrow. A click opens its chat; its arrow unfolds its sessions without opening it. The open bot is
 * unfolded unless the person folded it.
 */
export function BotRow(props: {
  bot: Bot;
  bots: Bots;
  activity: BotActivity;
  /** The shown session, when it is this bot's. */
  shown?: string;
  onSession: (id: string) => void;
  onArchive?: (id: string) => void;
  /** The number of its key, while that shows. */
  number?: number;
  onMove?: (by: 1 | -1) => void;
}) {
  const { bot, bots, activity, shown, number, onMove } = props;
  const { state, line, home, chats, workers, threads, working, lastAt } = activity;
  const unread = useBotUnread()(activity);
  const [kept, keep] = useKept(`mesa.sidebar.bot.${bot.id}`);
  const open = shown !== undefined;
  const unfolded = open ? kept !== 'folded' : kept === 'unfolded';
  const toggle = () => {
    // What each bot does by itself is not kept: open it unfolds, else it is folded.
    if (unfolded) keep(open ? 'folded' : undefined);
    else keep(open ? undefined : 'unfolded');
  };
  const label = botLabel(bot.name);
  const of = { bot, bots, activity };
  const now = useNow();
  const Chevron = unfolded ? ChevronDown : ChevronRight;
  const row = (
    <>
      <BotContextMenu {...of}>
        <div className="group/bot relative">
          <BotHoverCard {...of}>
            <button
              type="button"
              data-testid="sidebar-bot"
              data-bot={bot.name}
              data-unread={unread || undefined}
              aria-current={open ? 'page' : undefined}
              className={cn(
                'flex w-full min-w-0 items-center gap-2.5 rounded-md px-2 py-1.5 text-left hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring',
                // Unfolded, the open line under it is the one selected.
                open && !unfolded && 'bg-ring/15 hover:bg-ring/20',
              )}
              onClick={() => void bots.openChat(bot.name)}
              onKeyDown={(event) => {
                const by = { ArrowUp: -1, ArrowDown: 1 }[event.key] as 1 | -1 | undefined;
                if (!onMove || !by || !event.altKey) return;
                event.preventDefault();
                onMove(by);
              }}
            >
              {/* Unfolded, the session that is unread has the dot. */}
              <BotAvatar avatar={bot.avatar} size={32} state={state} unread={unread && !unfolded} />
              <span className="min-w-0 flex-1">
                <span
                  className={cn(
                    'block truncate pr-10 text-[13px]',
                    open && 'font-medium',
                    unread && 'font-bold',
                  )}
                >
                  {label}
                  {bot.pin !== undefined && (
                    <Pin
                      role="img"
                      aria-label="Pinned"
                      className="ml-1 inline size-3 align-[-1px] text-muted-foreground"
                    />
                  )}
                  {bot.muted && (
                    <BellOff
                      role="img"
                      aria-label="Muted"
                      className="ml-1 inline size-3 align-[-1px] text-muted-foreground"
                    />
                  )}
                  {unread && unfolded && <span className="sr-only">, unread</span>}
                </span>
                <span
                  data-testid="bot-line"
                  className={cn('block truncate pr-5 text-[11px]', LINE[state])}
                >
                  {line}
                </span>
              </span>
            </button>
          </BotHoverCard>
          <span
            className={cn(
              'pointer-events-none absolute top-2 right-1.5 text-[11px] text-muted-foreground tabular-nums',
              !number && 'group-focus-within/bot:opacity-0 group-hover/bot:opacity-0',
            )}
          >
            {number ? (
              <Kbd className="-mt-0.5 flex">{number}</Kbd>
            ) : working > 0 ? (
              <span
                data-testid="bot-working"
                title={`${working} at work`}
                className="flex items-center gap-1 text-state-working"
              >
                <Spinner className="size-3" /> {working}
              </span>
            ) : (
              lastAt && shortAgo(lastAt, now)
            )}
          </span>
          {!number && (
            <span className="pointer-events-none absolute top-1.5 right-1 flex items-center">
              <BotMenu {...of} />
            </span>
          )}
          {(home || chats.length > 0 || workers.length > 0 || threads.length > 0) && (
            <button
              type="button"
              aria-label={`${unfolded ? 'Fold' : 'Unfold'} ${label}`}
              aria-expanded={unfolded}
              className="absolute right-1 bottom-1 rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
              onClick={toggle}
            >
              <Chevron aria-hidden className="size-3.5" />
            </button>
          )}
        </div>
      </BotContextMenu>
      <StartingSessions project={bot.name} starting={bots.starting} />
      {unfolded && (
        <BotThreads
          bot={bot}
          bots={bots}
          activity={activity}
          shown={shown}
          onSession={props.onSession}
          onArchive={props.onArchive}
        />
      )}
    </>
  );
  return onMove ? (
    <SortableCard as="li" id={bot.id}>
      {row}
    </SortableCard>
  ) : (
    <li>{row}</li>
  );
}
