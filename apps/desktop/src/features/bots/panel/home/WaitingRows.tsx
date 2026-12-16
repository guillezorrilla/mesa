import type { BotDetail } from '@mesa/core';
import { plainLine, shortAgo } from '@mesa/core/browser';
import { Clock, MessageSquare } from 'lucide-react';

/** What the pause holds back, in the order Resume gives it. */
export function WaitingRows({ waiting }: { waiting: BotDetail['waiting'] }) {
  return (
    <ul>
      {waiting.map((each, at) => {
        const Icon = each.kind === 'run' ? Clock : MessageSquare;
        const text = plainLine(each.kind === 'run' ? each.from : each.text);
        return (
          <li
            // biome-ignore lint/suspicious/noArrayIndexKey: two messages may be the same
            key={at}
            className="flex min-w-0 items-center gap-2 px-1.5 py-1.5 text-sm"
          >
            <Icon
              role="img"
              aria-label={each.kind === 'run' ? 'Run of a rule' : 'Message'}
              className="size-4 shrink-0 text-muted-foreground"
            />
            <span className="min-w-0 flex-1 truncate" title={text}>
              {text}
            </span>
            <time
              dateTime={each.since}
              className="shrink-0 text-muted-foreground text-xs tabular-nums"
            >
              {shortAgo(each.since, Date.now())}
            </time>
          </li>
        );
      })}
    </ul>
  );
}
