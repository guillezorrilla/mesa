import type { FoundChat } from '@mesa/core';
import { Hash, House, type LucideIcon, MessageCircle, SquareTerminal } from 'lucide-react';
import { Muted } from '@/components/text/Muted';
import { useOptional } from '@/lib/calls/useCommand';
import { ChatLine } from '../../chats/ChatLine';

const KINDS: Record<FoundChat['what'], readonly [LucideIcon, string]> = {
  home: [House, 'Home chat'],
  chat: [MessageCircle, 'Separate chat'],
  thread: [Hash, 'Slack thread'],
  worker: [SquareTerminal, 'Worker'],
};

/** The bot's chats and workers with the words, in their title first, then in what was said. */
export function ChatSearch(props: {
  name: string;
  search: string;
  /** The session shown now. */
  shown?: string;
  onOpen: (id: string) => void;
}) {
  const { data, error } = useOptional('bots.chatsFind', {
    name: props.name,
    search: props.search,
  });
  if (!data)
    return (
      <Muted className="px-2" role="status">
        {error?.message ?? 'Searching...'}
      </Muted>
    );
  return (
    <div className="space-y-2">
      {data.chats.length ? (
        <ul aria-label="Chats found">
          {data.chats.map((chat) => {
            const [Icon, kind] = KINDS[chat.what];
            return (
              <li key={chat.id}>
                <ChatLine
                  current={props.shown === chat.id}
                  icon={
                    <Icon aria-hidden className="mx-0.5 size-4 shrink-0 text-muted-foreground" />
                  }
                  title={chat.what === 'home' ? kind : chat.name || kind}
                  said={chat.said?.excerpt ?? (chat.endedAt ? `${kind}, ended` : kind)}
                  at={chat.said?.at ?? chat.at}
                  onOpen={() => props.onOpen(chat.id)}
                />
              </li>
            );
          })}
        </ul>
      ) : (
        <Muted className="px-2">No chat or worker has those words.</Muted>
      )}
      {data.truncated && (
        <Muted size="xs" className="px-2">
          Older chats, or the start of long ones, were not searched.
        </Muted>
      )}
    </div>
  );
}
