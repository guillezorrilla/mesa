import type { GroupDetail } from '@mesa/core';
import { groupRows } from '@mesa/core/browser';
import { ArrowDown, Users } from 'lucide-react';
import { CenteredState } from '@/components/status/CenteredState';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useChange } from '@/lib/calls/useChange';
import { EntryRow } from '../../activity/EntryRow';
import { useOpenItem } from '../../activity/openItem';
import { ItemNeedCard } from '../../panel/home/needs/SessionNeeds';
import type { BotSession, Bots } from '../../useBots';
import { itemOf, liveTurns } from '../groupActivity';
import { GroupMessageRow } from './GroupMessageRow';
import { TurnRow } from './TurnRow';
import { useChatEnd } from './useChatEnd';

/**
 * What was said in a group and done on its items, then who is at work, then what waits on the
 * person, answered there.
 */
export function GroupChat(props: {
  group: GroupDetail;
  bots: Bots;
  onReply: (name: string) => void;
  onOlder: () => void;
  onChanged: () => Promise<unknown>;
}) {
  const { group, bots, onChanged } = props;
  const openItem = useOpenItem();
  const { change, acting } = useChange(onChanged);
  const rows = groupRows(group);
  const needs = group.items.filter((item) => item.needs.length > 0);
  const sessions = bots.sessions.filter((row): row is BotSession => row.managed);
  const turns = liveTurns(group, bots);
  const end = useChatEnd(
    rows[0]?.id,
    [rows.at(-1)?.id, ...turns.map(({ bot }) => bot), needs.length].join(' '),
  );
  const chatOf = (name: string | undefined) =>
    sessions.find((row) => row.bot === name && row.botGroup === group.chat)?.id;
  const empty = !rows.length && !turns.length && !needs.length;
  return (
    <div className="relative min-h-0 flex-1">
      <div ref={end.view} className="h-full overflow-y-auto" onScroll={end.onScroll}>
        <div ref={end.list} className={empty ? 'h-full' : 'mx-auto max-w-3xl space-y-6 px-5 py-6'}>
          {empty && (
            <CenteredState
              icon={Users}
              title="Nothing said yet"
              message="Say what you want done. Type @ to ask one bot or everyone; they ask each other when they need to."
            />
          )}
          {group.more && (
            <div className="flex justify-center">
              <Button variant="ghost" size="sm" onClick={props.onOlder}>
                Load earlier messages
              </Button>
            </div>
          )}
          <ol aria-label="Messages" className="space-y-6 empty:hidden">
            {rows.map((row) => {
              if (row.kind === 'silent')
                return (
                  <li key={row.id} className="pl-9">
                    <Muted size="xs">{row.text}</Muted>
                  </li>
                );
              if (row.kind === 'entry') return <EntryRow key={row.id} entry={row.entry} said />;
              const chat = chatOf(row.message.bot);
              return (
                <GroupMessageRow
                  key={row.id}
                  message={row.message}
                  bots={bots}
                  onReply={props.onReply}
                  onSteps={chat ? () => bots.openView({ kind: 'session', id: chat }) : undefined}
                />
              );
            })}
          </ol>
          <ul aria-label="At work" className="space-y-4 empty:hidden">
            {turns.map((turn) => (
              <TurnRow
                key={`${turn.bot} ${turn.row?.id ?? turn.at}`}
                turn={turn}
                bots={bots}
                item={itemOf(group, turn.bot)}
                acting={acting}
                onStop={
                  turn.own
                    ? undefined
                    : () => void change('bots.groupStop', { id: group.chat, bot: turn.bot })
                }
              />
            ))}
          </ul>
          {needs.length > 0 && (
            <section aria-label="Needs you" className="space-y-4 rounded-xl border bg-card p-4">
              {needs.map((item) => (
                <ItemNeedCard
                  key={item.id}
                  item={item}
                  sessions={sessions}
                  onOpen={() => openItem?.(item.id)}
                  onDone={onChanged}
                />
              ))}
            </section>
          )}
        </div>
      </div>
      {end.away && (
        <Button
          size="sm"
          variant="outline"
          className="absolute bottom-3 left-1/2 -translate-x-1/2 rounded-full bg-card shadow-md"
          onClick={end.toEnd}
        >
          <ArrowDown aria-hidden /> {end.fresh ? 'New' : 'Latest'}
        </Button>
      )}
    </div>
  );
}
