import type { BotGroup } from '@mesa/core';
import { ChevronDown, MessageCirclePlus, PanelRight, Settings } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useChange } from '@/lib/calls/useChange';
import { LiveActions } from '@/lib/place/LiveActions';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { BotAvatar } from '../avatar/BotAvatar';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';
import { groupActivity } from './groupActivity';

/** Who is in the group and what they are at, its chats, and its panel and settings. */
export function GroupHeader(props: {
  group: BotGroup;
  bots: Bots;
  panel: boolean;
  onPanel: () => void;
  onSettings: () => void;
  onChanged: () => Promise<unknown>;
}) {
  const { group, bots } = props;
  const now = useNow();
  const { change, acting } = useChange(props.onChanged);
  const { members, needs, line, rest } = groupActivity(group, bots, now);
  const start = async () => {
    const made = await change('bots.groupChat', { id: group.id });
    if (made) bots.openView({ kind: 'bot-group', id: made.chat });
  };
  const title = group.chats.find(({ id }) => id === group.chat)?.title;
  return (
    <header className="flex h-14 shrink-0 items-center gap-3 border-b px-4">
      <span className="hidden shrink-0 gap-2 sm:flex">
        {members.map(({ bot, activity }) => (
          <button
            key={bot.id}
            type="button"
            title={`${botLabel(bot.name)}: ${activity.line}`}
            aria-label={`Open ${botLabel(bot.name)}'s own chat`}
            className="flex rounded focus-visible:outline-2 focus-visible:outline-ring"
            onClick={() => void bots.openChat(bot.name)}
          >
            <BotAvatar avatar={bot.avatar} size={24} state={activity.state} />
          </button>
        ))}
      </span>
      <div className="min-w-0 flex-1">
        <h2 className="truncate font-semibold text-sm">{group.name}</h2>
        <p
          data-testid="group-line"
          className={cn(
            'truncate text-muted-foreground text-xs',
            needs > 0 && 'text-state-waiting',
          )}
        >
          {line ?? rest}
        </p>
      </div>
      <div className="flex shrink-0 items-center">
        <LiveActions>
          {group.chats.length > 1 ? (
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button variant="ghost" size="sm" className="max-w-48 text-muted-foreground">
                  <span className="truncate">{title ?? chatName(group, group.chat)}</span>
                  <ChevronDown aria-hidden />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" className="max-w-72">
                {[...group.chats].reverse().map((chat) => (
                  <DropdownMenuCheckboxItem
                    key={chat.id}
                    checked={chat.id === group.chat}
                    onCheckedChange={() => bots.openView({ kind: 'bot-group', id: chat.id })}
                  >
                    <span className="truncate">{chat.title ?? chatName(group, chat.id)}</span>
                  </DropdownMenuCheckboxItem>
                ))}
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={() => void start()}>
                  <MessageCirclePlus aria-hidden className="size-4" /> New chat
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          ) : (
            <IconButton
              label="New chat"
              icon={MessageCirclePlus}
              disabled={acting}
              onClick={() => void start()}
            />
          )}
          <IconButton label="Group settings" icon={Settings} onClick={props.onSettings} />
        </LiveActions>
        <IconButton
          label={props.panel ? 'Hide the panel' : 'Show who works on what'}
          icon={PanelRight}
          active={props.panel}
          onClick={props.onPanel}
        />
      </div>
    </header>
  );
}

/** A chat with no title: the group's first, or one where nothing was said. */
const chatName = (group: BotGroup, id: string) =>
  id === group.id ? 'First chat' : `Chat ${id.split('~')[1]}`;
