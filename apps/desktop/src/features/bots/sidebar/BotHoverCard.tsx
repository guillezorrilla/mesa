import { type ReactNode, useId, useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { HoverCard, HoverCardContent, HoverCardTrigger } from '@/components/ui/hover-card';
import { useCommand } from '@/lib/calls/useCommand';
import { BotAvatar } from '../avatar/BotAvatar';
import { botLabel } from '../botName';
import type { BotMenuProps } from './BotMenuItems';

/** How many of the things that need the person the card names. */
const NAMED = 3;

/**
 * The card of a bot's row, beside it while the pointer rests on the row or the keyboard is on it.
 * Opening the chat or the row's menu puts it away until the pointer comes back.
 */
export function BotHoverCard({ children, ...of }: BotMenuProps & { children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const [quiet, setQuiet] = useState(false);
  const id = useId();
  const away = () => {
    setOpen(false);
    setQuiet(true);
  };
  const back = () => setQuiet(false);
  return (
    <HoverCard
      open={open}
      onOpenChange={(next) => setOpen(next && !quiet)}
      openDelay={500}
      closeDelay={100}
    >
      <HoverCardTrigger
        asChild
        aria-describedby={open ? id : undefined}
        onClick={away}
        onContextMenu={away}
        onPointerLeave={back}
        onBlur={back}
        // A click, or a menu or a dialog that gives the focus back, is no keyboard on the row.
        onFocus={(event) => {
          if (!event.currentTarget.matches(':focus-visible')) event.preventDefault();
        }}
      >
        {children}
      </HoverCardTrigger>
      <HoverCardContent id={id} side="right" align="start" className="w-72 space-y-3 p-3">
        <Card {...of} />
      </HoverCardContent>
    </HoverCard>
  );
}

/** Who the bot is, what it is for, what it does now and what needs the person. */
function Card({ bot, activity }: BotMenuProps) {
  const { name } = bot;
  const { data: detail, error } = useCommand('bots.show', { name });
  const asks = useCommand('bots.items', { name }).data?.needsYou ?? [];
  return (
    <>
      <div className="flex items-start gap-3">
        <BotAvatar avatar={bot.avatar} size={48} state={activity.state} />
        <div className="min-w-0 flex-1">
          <p className="truncate font-semibold text-sm">{botLabel(name)}</p>
          <p className="line-clamp-2 text-muted-foreground text-xs">{activity.line}</p>
        </div>
      </div>
      {(detail?.purpose || error) && (
        <p className="line-clamp-4 text-sm">{detail?.purpose ?? error?.message}</p>
      )}
      {asks.length > 0 && (
        <div className="space-y-1 border-t pt-2.5">
          <Muted size="xs">Needs you</Muted>
          <ul className="space-y-1 text-sm">
            {asks.slice(0, NAMED).map((item) => (
              <li key={item.id} className="truncate">
                <span className="text-muted-foreground tabular-nums">#{item.number}</span>{' '}
                {item.title}
              </li>
            ))}
          </ul>
          {asks.length > NAMED && <Muted size="xs">and {asks.length - NAMED} more</Muted>}
        </div>
      )}
    </>
  );
}
