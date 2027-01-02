import type { ItemNeed } from '@mesa/core';
import { crewTitle } from '@mesa/core/browser';
import { clock } from '@/lib/time/clock';
import { BotAvatar } from '../../../avatar/BotAvatar';
import { botLabel } from '../../../botName';
import { NeedAnswer } from '../../home/needs/NeedAnswer';
import type { BotWork } from '../../useBotWork';
import { needOf } from './itemNeed';

/** What the item waits for, pinned under its activity: who asks, then the question and its answer. */
export function ItemAsk({ work, need }: { work: BotWork; need: ItemNeed }) {
  const { by, at } = needOf(need);
  const row = work.sessions.find(({ id }) => id === by);
  const name = !row || row.home ? botLabel(work.bot.name) : crewTitle(row);
  return (
    <div className="space-y-2">
      <p className="flex min-w-0 items-center gap-2 text-muted-foreground text-xs">
        <BotAvatar avatar={work.bot.avatar} size={16} />
        <span className="shrink-0 font-medium text-foreground">{name}</span>
        {at && (
          <time dateTime={at} className="ml-auto shrink-0 tabular-nums">
            {clock(at)}
          </time>
        )}
      </p>
      <NeedAnswer open need={need} onDone={work.refresh} />
    </div>
  );
}
