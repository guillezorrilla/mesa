import { Clock, X } from 'lucide-react';
import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';
import { BotAvatar } from '../avatar/BotAvatar';
import { useBotsContext } from '../useBots';
import type { ChatTabs } from './useChatTabs';

/** The bot's Home chat and the runs opened beside it, under the session bar; none open, no bar. */
export function ChatTabsBar({ session, tabs }: { session: string; tabs: ChatTabs }) {
  const bots = useBotsContext();
  const bot = bots?.ofSession(session);
  const row = bots?.sessions.find(({ id }) => id === session);
  if (!tabs.tabs.length) return null;
  const tab = (current: boolean, onShow: () => void, inside: ReactNode) => (
    <button
      type="button"
      aria-current={current ? 'page' : undefined}
      className={cn(
        '-mb-px flex h-10 min-w-0 items-center gap-2 border-transparent border-b-2 px-2 text-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring focus-visible:-outline-offset-2',
        current && 'border-foreground text-foreground',
      )}
      onClick={onShow}
    >
      {inside}
    </button>
  );
  return (
    <nav
      aria-label="Its chats"
      className="flex shrink-0 items-center gap-1 overflow-x-auto overflow-y-hidden border-b px-3 text-sm [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
    >
      {tab(
        !tabs.shown,
        () => tabs.show(),
        <>
          {bot && <BotAvatar avatar={bot.avatar} size={16} />}
          <span className="max-w-48 truncate">
            {row?.managed && row.botChat ? row.name : 'Home chat'}
          </span>
        </>,
      )}
      {tabs.tabs.map(({ id, name }) => (
        <span key={id} className="flex min-w-0 shrink-0 items-center">
          {tab(
            tabs.shown?.id === id,
            () => tabs.show(id),
            <>
              <Clock aria-hidden className="size-3.5 shrink-0" />
              <span className="max-w-48 truncate">{name}</span>
            </>,
          )}
          <button
            type="button"
            aria-label={`Close ${name}`}
            className="rounded p-1 text-muted-foreground hover:bg-accent hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
            onClick={() => tabs.close(id)}
          >
            <X aria-hidden className="size-3.5" />
          </button>
        </span>
      ))}
    </nav>
  );
}
