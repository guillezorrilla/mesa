import type { BotDetail } from '@mesa/core';
import { plainLine } from '@mesa/core/browser';
import { Clock, MessageSquare } from 'lucide-react';
import { AgoTime } from '@/components/figures/AgoTime';
import { HomeRow } from './HomeRow';

/** What the pause holds back, in the order Resume gives it. */
export function WaitingRows({ waiting }: { waiting: BotDetail['waiting'] }) {
  return (
    <ul>
      {waiting.map((each, at) => {
        const Icon = each.kind === 'run' ? Clock : MessageSquare;
        const text = plainLine(each.kind === 'run' ? each.from : each.text);
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: two messages may be the same
          <li key={at}>
            <HomeRow
              mark={
                <Icon
                  role="img"
                  aria-label={each.kind === 'run' ? 'Run of a rule' : 'Message'}
                  className="text-muted-foreground"
                />
              }
              title={text}
            >
              <AgoTime at={each.since} />
            </HomeRow>
          </li>
        );
      })}
    </ul>
  );
}
