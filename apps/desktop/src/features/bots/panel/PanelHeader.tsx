import type { ItemGroup } from '@mesa/core';
import {
  CirclePause,
  CirclePlay,
  FileOutput,
  GitPullRequestArrow,
  ListFilter,
  MoreHorizontal,
  RotateCcw,
  Search,
  Settings,
} from 'lucide-react';
import { IconButton } from '@/components/controls/IconButton';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useAct } from '@/lib/calls/useAct';
import { useOptional } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
import { BotAvatar } from '../avatar/BotAvatar';
import { botActivity, needsYou } from '../botActivity';
import { botLabel } from '../botName';
import { usePauses } from '../pause/usePauses';
import type { Bots } from '../useBots';
import { nextAt } from '../when';
import { HOME_GROUPS } from './homeGroups';
import { nextRun } from './runWords';
import type { BotWork } from './useBotWork';

/** Who the bot is, what it is at, and what can be done with it. */
export function PanelHeader(props: {
  bots: Bots;
  work: BotWork;
  only: readonly ItemGroup[];
  onOnly: (only: readonly ItemGroup[]) => void;
  onSearch: () => void;
  onSettings: () => void;
}) {
  const now = useNow();
  const { bots, work, only } = props;
  const { bot, waits } = work;
  const { act, acting } = useAct();
  const { resume } = usePauses(bots);
  const activity = botActivity(bot, bots.sessions, now);
  const needs = waits.count > 0;
  const next = activity.state === 'idle' && work.detail && nextRun(work.detail);
  const library = useOptional('library.status').data;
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
        <IconButton label="Settings" icon={Settings} onClick={props.onSettings} />
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <IconButton label={`${botLabel(bot.name)} menu`} icon={MoreHorizontal} />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            {bot.paused ? (
              <DropdownMenuItem
                disabled={acting}
                onSelect={() =>
                  void act(async () => {
                    await resume(bot.name);
                    await work.refresh();
                    return undefined;
                  })
                }
              >
                <CirclePlay aria-hidden /> Resume
              </DropdownMenuItem>
            ) : (
              <DropdownMenuItem onSelect={() => bots.openDialog({ kind: 'pause', name: bot.name })}>
                <CirclePause aria-hidden /> Pause
              </DropdownMenuItem>
            )}
            <DropdownMenuItem onSelect={() => bots.openDialog({ kind: 'fresh', name: bot.name })}>
              <RotateCcw aria-hidden /> Fresh start
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={() => bots.openDialog({ kind: 'export', name: bot.name })}>
              <FileOutput aria-hidden /> Export
            </DropdownMenuItem>
            {library?.joined && (
              <DropdownMenuItem
                onSelect={() => bots.openDialog({ kind: 'propose', name: bot.name })}
              >
                <GitPullRequestArrow aria-hidden /> Propose to {library.name}
              </DropdownMenuItem>
            )}
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
    </header>
  );
}
