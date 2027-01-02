import type { ProjectRow } from '@mesa/core';
import {
  Bot as BotIcon,
  CirclePause,
  ListFilter,
  MoreHorizontal,
  Plus,
  Search,
  Users,
} from 'lucide-react';
import { useState } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { Muted } from '@/components/text/Muted';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Input } from '@/components/ui/input';
import { SidebarGroup } from '@/features/sidebar/SidebarGroup';
import { LiveActions } from '@/lib/place/LiveActions';
import { useNow } from '@/lib/time/useNow';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { BOT_STATE_LABEL, BotAvatar } from '../avatar/BotAvatar';
import { type BotState, neediestFirst, needWords, withActivity } from '../botActivity';
import { botLabel } from '../botName';
import { UnreadDot } from '../unread/UnreadDot';
import { useBotUnread } from '../unread/useBotUnread';
import { useBotsContext } from '../useBots';
import { BotList } from './BotList';
import { GroupRows } from './GroupRows';
import { NeedsYouRow } from './NeedsYouRow';
import { NoBotsYet } from './NoBotsYet';

/** How many avatars the folded group shows; the rest are a number. */
const FOLDED = 4;
const FILTERS = ['needs-you', 'working', 'paused'] as const;

/**
 * The sidebar's Bots: each bot's row with what it is doing (BotList), found by its name, its work or
 * its state, or the first avatars while folded.
 */
export function BotsGroup(props: {
  view: WorkspaceView;
  onView: (view: WorkspaceView) => void;
  /** Asks whether to archive or delete a bot's session. */
  onArchiveSession?: (id: string) => void;
  /** For the names of their groups by project. */
  projects?: readonly ProjectRow[];
}) {
  const now = useNow();
  const { view } = props;
  const bots = useBotsContext();
  const unread = useBotUnread();
  const [search, setSearch] = useState<string>();
  const [only, setOnly] = useState<readonly BotState[]>([]);
  if (!bots) return null;
  const all = withActivity(bots.bots ?? [], bots.sessions, now);
  const shown = view.kind === 'session' ? view.id : undefined;
  const open = bots.ofSession(shown);
  const words = (search ?? '').trim().toLowerCase();
  const found = all.filter(({ bot, activity }) => {
    const said = [bot.name, botLabel(bot.name), ...(bot.items ?? [])].join('\n').toLowerCase();
    return said.includes(words) && (!only.length || only.includes(activity.state));
  });
  const needing = all.filter(({ activity }) => activity.state === 'needs-you');
  // Folded there is room for a few: the ones that need the person first.
  const first = neediestFirst(all);
  return (
    <SidebarGroup
      name="Bots"
      icon={BotIcon}
      folded={
        all.length > 0 && (
          <span className="ml-auto flex shrink-0 items-center gap-1.5 pr-1">
            {needing.length > 0 && (
              <span data-testid="bots-need-you" className="text-state-waiting text-xs">
                {needWords(needing.length)}
              </span>
            )}
            {first.slice(0, FOLDED).map(({ bot, activity }) => (
              <span key={bot.id} title={`${botLabel(bot.name)}: ${activity.line}`} className="flex">
                <BotAvatar
                  avatar={bot.avatar}
                  size={24}
                  state={activity.state}
                  unread={unread(activity)}
                />
              </span>
            ))}
            {all.length > FOLDED && (
              <span className="flex items-center gap-1 text-muted-foreground text-xs">
                +{all.length - FOLDED}
                {first.slice(FOLDED).some(({ activity }) => unread(activity)) && (
                  <UnreadDot label="Unread" />
                )}
              </span>
            )}
          </span>
        )
      }
      actions={(unfolded) => (
        <>
          {unfolded && all.length > 0 && (
            <>
              <IconButton
                label="Search bots"
                icon={Search}
                size="icon-xs"
                active={search !== undefined}
                onClick={() => setSearch(search === undefined ? '' : undefined)}
              />
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <IconButton
                    label="Filter bots"
                    icon={ListFilter}
                    size="icon-xs"
                    active={only.length > 0}
                  />
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end">
                  {FILTERS.map((state) => (
                    <DropdownMenuCheckboxItem
                      key={state}
                      checked={only.includes(state)}
                      onCheckedChange={(on) =>
                        setOnly(on ? [...only, state] : only.filter((each) => each !== state))
                      }
                    >
                      {BOT_STATE_LABEL[state]}
                    </DropdownMenuCheckboxItem>
                  ))}
                </DropdownMenuContent>
              </DropdownMenu>
              <DropdownMenu>
                <LiveActions>
                  <DropdownMenuTrigger asChild>
                    <IconButton label="Bots menu" icon={MoreHorizontal} size="icon-xs" />
                  </DropdownMenuTrigger>
                </LiveActions>
                <DropdownMenuContent align="end">
                  {all.length > 1 && !bots.off && (
                    <DropdownMenuItem onSelect={() => bots.openDialog({ kind: 'group' })}>
                      <Users aria-hidden /> New group
                    </DropdownMenuItem>
                  )}
                  <DropdownMenuCheckboxItem
                    checked={bots.places.byProject}
                    onCheckedChange={(on) => void bots.places.setByProject(on)}
                  >
                    Group by project
                  </DropdownMenuCheckboxItem>
                  <DropdownMenuItem onSelect={() => bots.openDialog({ kind: 'pause-several' })}>
                    <CirclePause aria-hidden /> Pause or resume several
                  </DropdownMenuItem>
                </DropdownMenuContent>
              </DropdownMenu>
            </>
          )}
          {/* Folded, the avatars take its place; the app's + menu still has it. */}
          {(unfolded || !all.length) && !bots.off && (
            <LiveActions>
              <IconButton
                label="New bot"
                icon={Plus}
                size="icon-xs"
                onClick={() => bots.openDialog({ kind: 'new' })}
              />
            </LiveActions>
          )}
        </>
      )}
    >
      {bots.bots?.length === 0 && <NoBotsYet bots={bots} />}
      {all.length > 0 && (
        <div className="pb-2">
          {bots.off && (
            <Muted size="xs" className="px-2 py-1">
              {bots.off}
            </Muted>
          )}
          <NeedsYouRow
            count={all.reduce((sum, { activity }) => sum + activity.needs, 0)}
            view={view}
            onView={props.onView}
          />
          {search !== undefined && (
            <Input
              autoFocus
              type="search"
              aria-label="Bot or work item"
              placeholder="Bot or work item"
              className="mb-1 h-8 text-xs"
              value={search}
              onChange={(event) => setSearch(event.target.value)}
              onKeyDown={(event) => {
                if (event.key !== 'Escape') return;
                event.stopPropagation();
                setSearch(undefined);
              }}
            />
          )}
          {found.length > 0 ? (
            <BotList
              bots={bots}
              found={found}
              filtered={words !== '' || only.length > 0}
              projects={props.projects}
              shown={shown}
              open={open}
              onSession={(id) => props.onView({ kind: 'session', id })}
              onArchive={props.onArchiveSession}
            />
          ) : (
            <Muted size="xs" className="px-2 py-1">
              No bot matches
            </Muted>
          )}
          {!words && !only.length && (
            <GroupRows
              bots={bots}
              view={view}
              onView={props.onView}
              shown={shown}
              open={open}
              onArchive={props.onArchiveSession}
            />
          )}
        </div>
      )}
    </SidebarGroup>
  );
}
