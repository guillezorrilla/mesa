import type { BotDetail, BotWait } from '@mesa/core';
import { Clock, GitPullRequest } from 'lucide-react';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
import { nextAt } from '../../when';
import { HomeRow } from '../home/HomeRow';

/** What the bot waits for once: what it will do then, and what it waits for. None shows nothing. */
export function WaitRows({ bot, onChanged }: { bot: BotDetail; onChanged: () => Promise<void> }) {
  const run = useRun();
  const { act, acting } = useAct();
  const now = useNow();
  if (!bot.waits.length) return null;
  return (
    <FoldGroup name="Waits" count={bot.waits.length}>
      <ul>
        {bot.waits.map((wait) => {
          const Icon = wait.url ? GitPullRequest : Clock;
          return (
            <li key={wait.id} className="flex items-center gap-1">
              <div className="min-w-0 flex-1">
                <HomeRow
                  mark={<Icon aria-hidden className="text-muted-foreground" />}
                  title={wait.note}
                  note={waitWords(wait, now, !!bot.paused)}
                />
              </div>
              <Button
                type="button"
                size="xs"
                variant="ghost"
                className="-mr-1.5 text-muted-foreground"
                aria-label={`Cancel the wait: ${wait.note}`}
                disabled={acting}
                onClick={() =>
                  void act(async () => {
                    if (await run('bots.waitCancel', { name: bot.name, id: wait.id }))
                      await onChanged();
                    return undefined;
                  })
                }
              >
                Cancel
              </Button>
            </li>
          );
        })}
      </ul>
    </FoldGroup>
  );
}

/** What `wait` waits for, with its item and when it expires; once it is over, why the bot is not told yet. */
function waitWords(wait: BotWait, now: number, paused: boolean) {
  const what = wait.ended
    ? `Over, ${paused ? 'sent once it is resumed' : (wait.held ?? 'about to be sent')}`
    : wait.at
      ? `Waiting until ${nextAt(wait.at, now)}`
      : wait.reason;
  const item = wait.number ? `, for item #${wait.number}` : '';
  const expires = wait.expiresAt && !wait.ended ? `, expires ${nextAt(wait.expiresAt, now)}` : '';
  return what + item + expires;
}
