import type { Bot, TreeRow } from '@mesa/core';
import { type SearchHit, sessionDetail } from '@mesa/core/browser';
import { TerminalSquare } from 'lucide-react';
import { Kbd } from '@/components/text/Kbd';
import { CommandItem } from '@/components/ui/command';
import { BotAvatar } from '@/features/bots/avatar/BotAvatar';
import { SessionAgentIcon } from '@/features/sessions/state/SessionAgentIcon';
import { StateBadge } from '@/features/sessions/state/StateBadge';
import { hitIcon } from './hitIcon';

/**
 * A hit as an icon over two lines: its label, and its detail and key; a session's its
 * sessionDetail, with its state as a badge.
 */
export function PaletteRow(props: {
  hit: SearchHit;
  session?: TreeRow;
  /** The bot a hit names, which shows its picture. */
  bot?: Bot;
  switcher: boolean;
  onChoose: () => void;
}) {
  const { hit, session, bot, switcher } = props;
  const Icon = session?.agent === 'terminal' ? TerminalSquare : hitIcon(hit);
  return (
    <CommandItem
      value={`${hit.kind}:${hit.id}`}
      disabled={hit.disabled}
      data-testid="palette-hit"
      onSelect={props.onChoose}
      className="group gap-3 rounded-md px-2 py-2"
    >
      {bot ? (
        <BotAvatar avatar={bot.avatar} size={16} />
      ) : session && session.agent !== 'terminal' ? (
        <SessionAgentIcon agent={session.agent} className="size-4 opacity-100" />
      ) : (
        <Icon
          aria-hidden
          className="size-[18px] text-muted-foreground group-data-[selected=true]:text-foreground"
        />
      )}
      <span className="min-w-0 flex-1">
        <span className="block truncate text-foreground/80 group-data-[selected=true]:text-foreground">
          {hit.label}
        </span>
        <span className="flex min-w-0 items-center gap-1 text-muted-foreground text-xs">
          <span className="truncate">
            {switcher && session ? sessionDetail(session) : hit.detail}
          </span>
          {hit.shortcut && (
            <span data-testid="palette-shortcut" className="flex shrink-0 items-center gap-1">
              {' • '}
              <Kbd shortcut={hit.shortcut} />
            </span>
          )}
        </span>
      </span>
      {switcher && session && <StateBadge state={session.lastState.state} />}
      <Kbd className="hidden group-data-[selected=true]:inline-flex">enter</Kbd>
    </CommandItem>
  );
}
