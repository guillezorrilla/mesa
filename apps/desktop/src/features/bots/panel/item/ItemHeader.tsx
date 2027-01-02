import type { BotItemDetail } from '@mesa/core';
import type { ReactNode } from 'react';
import { Muted } from '@/components/text/Muted';
import { clock } from '@/lib/time/clock';
import { useNow } from '@/lib/time/useNow';
import { since } from '../../when';
import type { BotWork } from '../useBotWork';
import { titleParts } from './itemTitle';

/** Where and when the item was added, from its first entry. */
function added({ activity, createdAt, chat }: BotItemDetail, work: BotWork, now: number) {
  const by = activity.find(({ kind }) => kind === 'added')?.by;
  const row = work.sessions.find(({ id }) => id === by);
  const spot = chat
    ? `in the chat "${chat.title}"`
    : !row || row.home
      ? 'in Home chat'
      : row.slack
        ? 'in a Slack thread'
        : row.automation
          ? 'in a monitor check'
          : 'by a worker';
  const where = by === 'person' ? 'by you' : spot;
  const day = since(createdAt, now);
  return `Added ${where}, ${day === 'today' ? '' : `${day} `}${clock(createdAt)}`;
}

/** What the item is, and where it stands: `state` is the menu that moves it. */
export function ItemHeader(props: { item: BotItemDetail; work: BotWork; state: ReactNode }) {
  const now = useNow();
  const { item } = props;
  const { headline, rest } = titleParts(item.title);
  return (
    <header className="space-y-2">
      <h2 className="text-pretty break-words font-semibold text-base leading-snug">
        <span className="font-normal text-muted-foreground tabular-nums">#{item.number}</span>{' '}
        {headline}
      </h2>
      {rest && <p className="text-pretty break-words leading-relaxed">{rest}</p>}
      <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1.5 pt-1">
        {props.state}
        <Muted size="xs">
          {item.assignee && 'Yours now. '}
          {added(item, props.work, now)}
          {item.stale && `. Stale: no change for ${item.stale} days`}
        </Muted>
      </div>
    </header>
  );
}
