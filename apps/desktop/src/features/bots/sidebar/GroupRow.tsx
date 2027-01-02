import type { Bot, GroupRow as Group } from '@mesa/core';
import { shortAgo } from '@mesa/core/browser';
import { ChevronDown, ChevronRight } from 'lucide-react';
import { Spinner } from '@/components/status/Spinner';
import { useKept, useKeptLive } from '@/lib/keptValue';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import type { WorkspaceView } from '@/lib/window/workspaceView';
import { BotAvatar } from '../avatar/BotAvatar';
import { botLabel } from '../botName';
import { groupActivity } from '../groups/groupActivity';
import { groupOf, seenKey } from '../groups/groupIds';
import { UnreadDot } from '../unread/UnreadDot';
import type { Bots } from '../useBots';
import { BotRow } from './BotRow';
import { GroupContextMenu } from './GroupMenu';

/** How many pictures a group's own holds. */
const FACES = 4;

/**
 * One group in two lines: its bots' pictures, its name (bold with something unread) and what waits
 * on the person, who works or what was said last. A click opens its chat; its arrow unfolds its bots.
 */
export function GroupRow(props: {
  group: Group;
  bots: Bots;
  view: WorkspaceView;
  onView: (view: WorkspaceView) => void;
  shown?: string;
  open?: Bot;
  onArchive?: (id: string) => void;
}) {
  const { group, bots, view, onView } = props;
  const now = useNow();
  const [kept, keep] = useKept(`mesa.sidebar.group.${group.id}`);
  const seen = useKeptLive(seenKey(group.id)) ?? '';
  const { members, needs, working, line } = groupActivity(group, bots, now);
  const open = view.kind === 'bot-group' && groupOf(view.id) === group.id;
  const inside = members.some(({ bot }) => bot.id === props.open?.id);
  const unfolded = inside ? kept !== 'folded' : kept === 'unfolded';
  const unread = !open && group.last?.bot != null && group.last.at > seen;
  const said =
    group.last && `${group.last.bot ? botLabel(group.last.bot) : 'You'}: ${group.last.text}`;
  const Chevron = unfolded ? ChevronDown : ChevronRight;
  return (
    <li>
      <GroupContextMenu group={group} bots={bots}>
        <div className="relative">
          <button
            type="button"
            data-testid="sidebar-bot-group"
            data-unread={unread || undefined}
            aria-current={open ? 'page' : undefined}
            className={cn(
              'flex w-full min-w-0 items-center gap-2.5 rounded-md px-2 py-1.5 text-left hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring',
              open && 'bg-ring/15 hover:bg-ring/20',
            )}
            onClick={() => onView({ kind: 'bot-group', id: group.last?.chat ?? group.id })}
          >
            <span className="relative grid size-8 shrink-0 grid-cols-2 place-content-center overflow-hidden rounded">
              {members.slice(0, FACES).map(({ bot }) => (
                <BotAvatar key={bot.id} avatar={bot.avatar} size={16} />
              ))}
            </span>
            <span className="min-w-0 flex-1">
              <span
                className={cn(
                  'flex items-center gap-1.5 pr-10 text-[13px]',
                  open && 'font-medium',
                  unread && 'font-bold',
                )}
              >
                <span className="truncate">{group.name}</span>
                {unread && <UnreadDot label="Unread" />}
              </span>
              <span
                data-testid="group-row-line"
                className={cn(
                  'block truncate pr-5 text-[11px] text-muted-foreground',
                  working.length > 0 && 'text-state-working',
                  needs > 0 && 'text-state-waiting',
                )}
              >
                {line ?? said ?? group.members.map(botLabel).join(', ')}
              </span>
            </span>
          </button>
          <span className="pointer-events-none absolute top-2 right-1.5 text-[11px] text-muted-foreground tabular-nums">
            {working.length > 0 ? (
              <Spinner className="size-3 text-state-working" />
            ) : (
              group.lastAt && shortAgo(group.lastAt, now)
            )}
          </span>
          {members.length > 0 && (
            <button
              type="button"
              aria-label={`${unfolded ? 'Fold' : 'Unfold'} ${group.name}`}
              aria-expanded={unfolded}
              className="absolute right-1 bottom-1 rounded p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
              onClick={() => {
                if (unfolded) keep(inside ? 'folded' : undefined);
                else keep(inside ? undefined : 'unfolded');
              }}
            >
              <Chevron aria-hidden className="size-3.5" />
            </button>
          )}
        </div>
      </GroupContextMenu>
      {unfolded && (
        <ul aria-label={`Bots of ${group.name}`} className="ml-4 space-y-0.5 border-l pl-1.5">
          {members.map(({ bot, activity }) => (
            <BotRow
              key={bot.id}
              bot={bot}
              bots={bots}
              activity={activity}
              shown={props.open?.id === bot.id ? props.shown : undefined}
              onSession={(id) => onView({ kind: 'session', id })}
              onArchive={props.onArchive}
            />
          ))}
        </ul>
      )}
    </li>
  );
}
