import type { GroupDetail } from '@mesa/core';
import { waitingForInput } from '@mesa/core/browser';
import { Settings2, Square, Users } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { CenteredState } from '@/components/status/CenteredState';
import { RetryState } from '@/components/status/RetryState';
import { Spinner } from '@/components/status/Spinner';
import { WorkingState } from '@/components/status/WorkingState';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { LiveActions } from '@/lib/place/LiveActions';
import { BotAvatar } from '../avatar/BotAvatar';
import { botLabel } from '../botName';
import { type Bots, useBotsContext } from '../useBots';
import { GroupComposer } from './GroupComposer';
import { GroupMessageRow } from './GroupMessageRow';
import { useGroup } from './useGroup';

/** The chat with the group `id`: what was said, who is at work, and the box to say something. */
export function GroupScreen({ id }: { id: string }) {
  const bots = useBotsContext();
  const group = useGroup(id);
  const { data } = group;
  if (!bots || (!data && !group.error)) return <WorkingState>Loading the group</WorkingState>;
  if (!data)
    return group.error?.code === 'not_found' ? (
      <CenteredState icon={Users} title="No such group" message="It was removed." />
    ) : (
      <RetryState message={group.error?.message ?? ''} onRetry={() => void group.refresh()} />
    );
  return (
    <section aria-label={data.name} className="flex h-full min-w-0 flex-col">
      <Header group={data} bots={bots} onChanged={group.refresh} />
      <Messages group={data} bots={bots} />
      <GroupComposer key={data.id} group={data} bots={bots} onPosted={group.refresh} />
    </section>
  );
}

type Of = { group: GroupDetail; bots: Bots };

function Header({ group, bots, onChanged }: Of & { onChanged: () => Promise<void> }) {
  const run = useRun();
  const { act, acting } = useAct();
  return (
    <header className="flex shrink-0 items-center gap-3 border-b px-4 py-2.5">
      <span className="flex shrink-0 gap-1">
        {group.members.map((name) => {
          const bot = bots.named(name);
          return (
            bot && (
              <span key={name} title={botLabel(name)} className="flex">
                <BotAvatar
                  avatar={bot.avatar}
                  size={24}
                  state={bot.paused ? 'paused' : undefined}
                />
              </span>
            )
          );
        })}
      </span>
      <div className="min-w-0 flex-1">
        <h2 className="truncate font-medium text-sm">{group.name}</h2>
        {group.lead && (
          <p className="truncate text-muted-foreground text-xs">{botLabel(group.lead)} leads</p>
        )}
      </div>
      <LiveActions>
        {group.open.length > 0 && (
          <Button
            size="sm"
            variant="outline"
            data-testid="stop-group"
            disabled={acting}
            onClick={() =>
              void act(async () => {
                const stopped = await run('bots.groupStop', { id: group.id });
                await onChanged();
                return stopped?.warning ? { text: stopped.warning, tone: 'alert' } : undefined;
              })
            }
          >
            <Square aria-hidden /> Stop all
          </Button>
        )}
        <IconButton
          label="Group settings"
          icon={Settings2}
          onClick={() => bots.openDialog({ kind: 'group', id: group.id })}
        />
      </LiveActions>
    </header>
  );
}

function Messages({ group, bots }: Of) {
  const end = useRef<HTMLDivElement>(null);
  const last = group.messages.at(-1)?.n;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new message is what scrolls.
  // In braces: newer browsers return a promise, which React would take for a cleanup.
  useEffect(() => {
    end.current?.scrollIntoView?.({ block: 'end' });
  }, [last, group.open.length]);
  if (!group.messages.length)
    return (
      <div className="min-h-0 flex-1">
        <CenteredState
          icon={Users}
          title="Nothing said yet"
          message="Ask the lead, one bot or everyone. They can ask each other, and the lead sums up."
        />
      </div>
    );
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <ol aria-label="Messages" className="mx-auto max-w-3xl space-y-5 px-4 py-5">
        {group.messages.map((message) => (
          <GroupMessageRow key={message.n} message={message} bots={bots} />
        ))}
      </ol>
      <ul aria-label="At work" className="mx-auto max-w-3xl space-y-1.5 px-4 pb-4 empty:hidden">
        {group.open.map((turn) => {
          const row = bots.sessions.find(({ id }) => id === turn.session);
          const asks = row && waitingForInput(row);
          return (
            <li
              key={`${turn.bot} ${turn.at}`}
              className="flex items-center gap-2 text-muted-foreground text-xs"
            >
              {asks ? (
                <span className="text-state-waiting">{botLabel(turn.bot)} needs you.</span>
              ) : (
                <>
                  {turn.state !== 'waiting' && <Spinner className="size-3" />}
                  {botLabel(turn.bot)} {turn.state === 'waiting' ? 'is next' : 'is working'}
                </>
              )}
              {turn.session && (
                <Button
                  variant="link"
                  size="sm"
                  className="h-auto p-0 text-xs"
                  onClick={() => bots.openView({ kind: 'session', id: turn.session ?? '' })}
                >
                  Open its chat
                </Button>
              )}
            </li>
          );
        })}
      </ul>
      <div ref={end} />
    </div>
  );
}
