import type { ItemGroup } from '@mesa/core';
import { ListFilter, MoreHorizontal, Search, Settings, SquareCheck } from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useNow } from '@/lib/time/useNow';
import { BotAvatar } from '../avatar/BotAvatar';
import { botActivity, needsYou } from '../botActivity';
import { botLabel } from '../botName';
import { BotMenuItems } from '../sidebar/BotMenuItems';
import type { Bots } from '../useBots';
import { nextAt } from '../when';
import { HOME_GROUPS } from './home/homeGroups';
import { nextRun } from './runWords';
import type { BotWork } from './useBotWork';

/** Who the bot is, what it is at, and what can be done with it. */
export function PanelHeader(props: {
  bots: Bots;
  work: BotWork;
  /** The groups of Home to leave; none where they do not show. */
  only?: readonly ItemGroup[];
  onOnly: (only: readonly ItemGroup[]) => void;
  /** Starts a selection of Home's items; none where there is nothing to select. */
  onSelect?: () => void;
  onSearch: () => void;
  onSettings: () => void;
}) {
  const now = useNow();
  const { bots, work, only } = props;
  const { bot, waits } = work;
  const activity = botActivity(bot, bots.sessions, now);
  const needs = waits.count > 0;
  const next = activity.state === 'idle' && work.detail && nextRun(work.detail);
  return (
    <header className="flex items-center gap-3 px-4 pt-4 pb-3">
      <BotAvatar avatar={bot.avatar} size={48} state={needs ? 'needs-you' : activity.state} />
      <div className="min-w-0 flex-1">
        <h2 className="truncate font-semibold text-base">{botLabel(bot.name)}</h2>
        <p data-testid="bot-counts" className="truncate text-muted-foreground text-xs">
          {needs ? (
            <span className="text-state-waiting">
              {needsYou(waits.count, bot, activity.working)}
            </span>
          ) : (
            (next && `Idle, next ${nextAt(next.at, now)}, ${next.name}`) || activity.line
          )}
        </p>
      </div>
      <div className="flex shrink-0 items-center">
        <IconButton label="Find an item" icon={Search} onClick={props.onSearch} />
        {only && (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <IconButton label="Filter groups" icon={ListFilter} active={only.length > 0} />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              {HOME_GROUPS.map(([group, name]) => (
                <DropdownMenuCheckboxItem
                  key={group}
                  checked={only.includes(group)}
                  onCheckedChange={(on) =>
                    props.onOnly(on ? [...only, group] : only.filter((each) => each !== group))
                  }
                >
                  {name}
                </DropdownMenuCheckboxItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
        )}
        {props.onSelect && (
          <IconButton label="Select items" icon={SquareCheck} onClick={props.onSelect} />
        )}
        <IconButton label="Settings" icon={Settings} onClick={props.onSettings} />
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <IconButton label={`${botLabel(bot.name)} menu`} icon={MoreHorizontal} />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <BotMenuItems
              bot={bot}
              bots={bots}
              activity={activity}
              onChanged={work.refresh}
              Item={DropdownMenuItem}
              Separator={DropdownMenuSeparator}
            />
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
    </header>
  );
}
