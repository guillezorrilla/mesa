import type { ItemNeed } from '@mesa/core';
import { crewTitle, plainLine } from '@mesa/core/browser';
import { BotAvatar } from '../../avatar/BotAvatar';
import { botLabel } from '../../botName';
import { NeedAnswer, needSince } from '../home/NeedAnswer';
import type { BotWork } from '../useBotWork';

/** What the item waits for, pinned under its activity: who asks and what they said, and the answer. */
export function ItemAsk({ work, need }: { work: BotWork; need: ItemNeed }) {
  const asker =
    need.kind === 'gate'
      ? need.gate.by
      : need.kind === 'question'
        ? need.question.child
        : need.session;
  const row = work.sessions.find(({ id }) => id === asker);
  const name = !row || row.home ? botLabel(work.bot.name) : crewTitle(row);
  const at = needSince(need);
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
            {new Date(at).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })}
          </time>
        )}
      </p>
      <NeedAnswer open need={need} onDone={work.refresh} />
    </div>
  );
}
