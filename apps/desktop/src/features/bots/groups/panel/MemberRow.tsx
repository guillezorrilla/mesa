import type { Bot, GroupDetail } from '@mesa/core';
import { crewTitle, reportedState } from '@mesa/core/browser';
import { AgentMark } from '@/components/figures/AgentMark';
import { StateIcon } from '@/features/sessions/state/StateIcon';
import { cn } from '@/lib/utils';
import { BotAvatar } from '../../avatar/BotAvatar';
import { atWork, type BotActivity, lastWords, saysNow } from '../../botActivity';
import { botLabel } from '../../botName';
import { BotMenu } from '../../sidebar/BotMenu';
import { roleLabel } from '../../team/TeamMemberRow';
import type { BotSession, Bots } from '../../useBots';
import { itemOf } from '../groupActivity';
import { groupOf } from '../groupIds';

/**
 * A bot of the group and what it does now, with its workers at work under it. A click opens what it
 * works in: its chat for this group, else its own.
 */
export function MemberRow(props: {
  bot: Bot;
  activity: BotActivity;
  group: GroupDetail;
  bots: Bots;
}) {
  const { bot, activity, group, bots } = props;
  const turn = group.open.find((each) => each.bot === bot.name);
  const chats = bots.sessions.filter(
    (row): row is BotSession =>
      row.managed && row.bot === bot.name && groupOf(row.botGroup ?? '') === group.id,
  );
  const here = chats.find((row) => row.botGroup === group.chat);
  const workers = activity.workers.filter(atWork);
  const role = group.roles[bot.name];
  const what = role ? roleLabel(role) : group.lead === bot.name ? 'Lead' : undefined;
  const working =
    chats.find(atWork) ?? (activity.home && atWork(activity.home) ? activity.home : undefined);
  const spoke = [...chats, activity.home]
    .flatMap((row) => (row?.lastReply ? [row] : []))
    .sort((a, b) => (b.lastReply?.at ?? '').localeCompare(a.lastReply?.at ?? ''))[0];
  const rests = activity.state === 'idle' && spoke ? lastWords(spoke) : activity.line;
  const line =
    activity.state === 'needs-you'
      ? activity.line
      : (saysNow(working) ??
        (turn?.state === 'waiting' ? 'Is next' : undefined) ??
        (working || turn || workers.length ? itemOf(group, bot.name) : undefined) ??
        (turn ? 'Working on its answer' : undefined) ??
        rests);
  const open = () =>
    here ? bots.openView({ kind: 'session', id: here.id }) : void bots.openChat(bot.name);
  return (
    <li data-testid={`group-member-${bot.name}`}>
      <div className="group/bot relative">
        <button
          type="button"
          className="-mx-1.5 flex w-[calc(100%+0.75rem)] min-w-0 items-center gap-3 rounded-md px-1.5 py-1.5 text-left hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
          onClick={open}
        >
          <BotAvatar
            avatar={bot.avatar}
            size={32}
            state={
              turn && turn.state !== 'waiting' && activity.state === 'idle'
                ? 'working'
                : activity.state
            }
          />
          <span className="min-w-0 flex-1 pr-6">
            <span className="flex min-w-0 items-center gap-1.5 text-sm">
              <span className="truncate">{botLabel(bot.name)}</span>
              {what && what.toLowerCase() !== bot.name && (
                <span className="shrink-0 text-muted-foreground text-xs">{what}</span>
              )}
              <AgentMark agent={bot.agent} className="size-3.5 shrink-0" />
            </span>
            <span
              className={cn(
                'block truncate text-muted-foreground text-xs',
                activity.state === 'needs-you' && 'text-state-waiting',
                activity.state === 'failed' && 'text-state-failed',
              )}
            >
              {line}
            </span>
          </span>
        </button>
        <span className="absolute top-2 right-0">
          <BotMenu bot={bot} bots={bots} activity={activity} />
        </span>
      </div>
      {workers.length > 0 && (
        <ul aria-label={`Workers of ${botLabel(bot.name)}`} className="pl-11">
          {workers.map((row) => (
            <li key={row.id}>
              <button
                type="button"
                className="flex w-full min-w-0 items-center gap-2 rounded-md px-1.5 py-1 text-left text-xs hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring [&>svg]:size-3.5 [&>svg]:shrink-0"
                onClick={() => bots.openView({ kind: 'session', id: row.id })}
              >
                <StateIcon state={reportedState(row)} />
                <span className="min-w-0 flex-1">
                  <span className="block truncate">{crewTitle(row)}</span>
                  {saysNow(row) && (
                    <span className="block truncate text-muted-foreground">{saysNow(row)}</span>
                  )}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}
