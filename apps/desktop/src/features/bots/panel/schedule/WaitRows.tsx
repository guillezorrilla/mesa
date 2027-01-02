import type { BotDetail } from '@mesa/core';
import { waitWords } from '@mesa/core/browser';
import { Clock, GitPullRequest } from 'lucide-react';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { useNow } from '@/lib/time/useNow';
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
