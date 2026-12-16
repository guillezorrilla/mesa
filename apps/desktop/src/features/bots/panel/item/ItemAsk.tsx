import type { ItemNeed } from '@mesa/core';
import { crewTitle, plainLine } from '@mesa/core/browser';
import { BotAvatar } from '../../avatar/BotAvatar';
import { botLabel } from '../../botName';
import { clock } from '../../when';
import { NeedAnswer } from '../home/NeedAnswer';
import { needOf } from '../itemNeed';
import type { BotWork } from '../useBotWork';

/** What the item waits for, pinned under its activity: who asks and what they said, and the answer. */
export function ItemAsk({ work, need }: { work: BotWork; need: ItemNeed }) {
  const { by, at } = needOf(need);
  const row = work.sessions.find(({ id }) => id === by);
  const name = !row || row.home ? botLabel(work.bot.name) : crewTitle(row);
  return (
    <div className="space-y-2">
      <p className="flex min-w-0 items-center gap-2 text-muted-foreground text-xs">
        <BotAvatar avatar={work.bot.avatar} size={16} />
        <span className="shrink-0 font-medium text-foreground">{name}</span>
        <span className="min-w-0 flex-1 truncate">
          {row?.lastReply && plainLine(row.lastReply.text)}
        </span>
        {at && (
          <time dateTime={at} className="shrink-0 tabular-nums">
            {clock(at)}
          </time>
        )}
      </p>
      <NeedAnswer open need={need} onDone={work.refresh} />
    </div>
  );
}
