import type { GroupMessage } from '@mesa/core';
import { duration } from '@mesa/core/browser';
import { AgoTime } from '@/components/figures/AgoTime';
import { MarkdownView } from '@/components/text/MarkdownView';
import { Muted } from '@/components/text/Muted';
import { PROSE } from '@/components/text/prose';
import { cn } from '@/lib/utils';
import { BotAvatar } from '../avatar/BotAvatar';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';

/** One message of a group: the person's at the right, a bot's under its name and picture. */
export function GroupMessageRow({ message, bots }: { message: GroupMessage; bots: Bots }) {
  const { from, text, to, took } = message;
  if (from === 'mesa')
    return (
      <li>
        <Muted size="xs">{text}</Muted>
      </li>
    );
  if (from === 'person')
    return (
      <li className="flex flex-col items-end gap-1">
        <span className="flex items-baseline gap-2 text-muted-foreground text-xs">
          To {to === 'everyone' ? 'everyone' : botLabel(to ?? '')} <AgoTime at={message.at} />
        </span>
        <p className="max-w-[85%] whitespace-pre-wrap break-words rounded-lg bg-muted px-3 py-2 text-sm">
          {text}
        </p>
      </li>
    );
  const name = message.bot ?? '';
  const bot = bots.named(name);
  return (
    <li className="flex gap-3">
      <span className="w-6 shrink-0 pt-0.5">
        {bot && <BotAvatar avatar={bot.avatar} size={24} />}
      </span>
      <div className="min-w-0 flex-1">
        <p className="flex items-baseline gap-2 text-sm">
          <span className="font-medium">{botLabel(name)}</span>
          {took !== undefined && (
            <span className="text-muted-foreground text-xs">
              worked {duration(Math.max(1, Math.round(took / 1000)))}
            </span>
          )}
          <AgoTime at={message.at} />
        </p>
        <div className={cn(PROSE, 'min-w-0 break-words')}>
          <MarkdownView text={text} />
        </div>
      </div>
    </li>
  );
}
