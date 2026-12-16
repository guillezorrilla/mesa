import type { Bot } from '@mesa/core';
import { StartingSessions } from '@/features/sessions/start/StartingSessions';
import { cn } from '@/lib/utils';
import { BotAvatar } from '../avatar/BotAvatar';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';
import { BotMenu } from './BotMenu';

/** One bot: its animal and its name, which open its chat, and its menu. */
export function BotRow(props: { bot: Bot; bots: Bots; selected: boolean }) {
  const { bot, bots, selected } = props;
  return (
    <li className="group/bot relative">
      <button
        type="button"
        data-testid="sidebar-bot"
        data-bot={bot.name}
        aria-current={selected ? 'page' : undefined}
        className={cn(
          'flex w-full min-w-0 items-center gap-3 rounded-md border border-transparent px-1.5 py-1.5 text-left hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring',
          selected && 'border-ring bg-ring/15 hover:bg-ring/20',
        )}
        onClick={() => void bots.openChat(bot.name)}
      >
        <BotAvatar avatar={bot.avatar} size={32} />
        <span className="truncate text-[13px]">{botLabel(bot.name)}</span>
      </button>
      <span className="absolute top-2 right-1.5">
        <BotMenu name={bot.name} bots={bots} />
      </span>
      <StartingSessions project={bot.name} starting={bots.starting} />
    </li>
  );
}
