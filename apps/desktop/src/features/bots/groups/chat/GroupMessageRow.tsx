import type { GroupMessage } from '@mesa/core';
import { duration } from '@mesa/core/browser';
import { Copy, Reply, SquareArrowOutUpRight } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { AgoTime } from '@/components/figures/AgoTime';
import { MarkdownView } from '@/components/text/MarkdownView';
import { Muted } from '@/components/text/Muted';
import { PROSE } from '@/components/text/prose';
import { useCopyText } from '@/lib/calls/useCopyText';
import { cn } from '@/lib/utils';
import { BotAvatar } from '../../avatar/BotAvatar';
import { botLabel } from '../../botName';
import type { Bots } from '../../useBots';
import { listed } from '../audience';

/** One message of a group: the person's at the right, a bot's under its name and picture. */
export function GroupMessageRow(props: {
  message: GroupMessage;
  bots: Bots;
  onReply: (name: string) => void;
  /** Opens the bot's own chat for this group, with its steps. */
  onSteps?: () => void;
}) {
  const { message, bots } = props;
  const copy = useCopyText();
  const { from, text, to, took } = message;
  if (from === 'mesa')
    return (
      <li className="pl-9">
        <Muted size="xs">{text}</Muted>
      </li>
    );
  if (from === 'person')
    return (
      <li className="flex flex-col items-end gap-1">
        <p className="max-w-[85%] whitespace-pre-wrap break-words rounded-2xl bg-muted px-3.5 py-2 text-[15px] leading-6">
          {text}
        </p>
        <span className="flex items-baseline gap-2 pr-1 text-muted-foreground text-xs">
          To {listed(to ?? [])} <AgoTime at={message.at} />
        </span>
      </li>
    );
  const name = message.bot ?? '';
  const bot = bots.named(name);
  const label = botLabel(name);
  return (
    <li className="group/message flex gap-3">
      <span className="w-6 shrink-0 pt-0.5">
        {bot && <BotAvatar avatar={bot.avatar} size={24} />}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex h-7 items-center gap-2 text-sm">
          <span className="font-medium">{label}</span>
          {took !== undefined && (
            <span className="text-muted-foreground text-xs">
              worked {duration(Math.max(1, Math.round(took / 1000)))}
            </span>
          )}
          <AgoTime at={message.at} />
          <span className="ml-auto flex opacity-0 focus-within:opacity-100 group-hover/message:opacity-100">
            <IconButton
              label={`Reply to ${label}`}
              icon={Reply}
              size="icon-xs"
              onClick={() => props.onReply(name)}
            />
            <IconButton
              label="Copy"
              icon={Copy}
              size="icon-xs"
              onClick={() => void copy(text, 'the message')}
            />
            {props.onSteps && (
              <IconButton
                label={`See how ${label} worked`}
                icon={SquareArrowOutUpRight}
                size="icon-xs"
                onClick={props.onSteps}
              />
            )}
          </span>
        </div>
        <div className={cn(PROSE, 'min-w-0 break-words')}>
          <MarkdownView text={text} />
        </div>
      </div>
    </li>
  );
}
