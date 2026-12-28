import type { BotDetail } from '@mesa/core';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { useTypedGuard } from '@/lib/window/useTypedGuard';
import { ConnectorsTab } from '../panel/connectors/ConnectorsTab';
import { GoalsTab } from '../panel/goals/GoalsTab';

/** These editors have forms of their own. Keep the bot draft mounted behind them. */
export function BotWorkDialog({ bot, refresh }: { bot: BotDetail; refresh: () => Promise<void> }) {
  const [panel, open] = useState<'Goals' | 'Who can ask'>();
  const guard = useTypedGuard();
  const work = { bot, detail: bot, refresh };
  return (
    <>
      <Button type="button" variant="outline" size="xs" onClick={() => open('Goals')}>
        Goals ({bot.goals.length})
      </Button>
      <Button type="button" variant="outline" size="xs" onClick={() => open('Who can ask')}>
        Who can ask
      </Button>
      {panel && (
        <Dialog
          open
          onOpenChange={(next) => {
            if (!next)
              guard.leave(() => {
                guard.stay();
                open(undefined);
              });
          }}
        >
          <DialogContent
            size="medium"
            {...guard.watch}
            className="max-h-[calc(100dvh-2rem)] grid-rows-[auto_minmax(0,1fr)] gap-0 p-0"
          >
            <DialogHeader className="px-6 pt-5">
              <DialogTitle>{panel}</DialogTitle>
              <DialogDescription>
                {panel === 'Goals'
                  ? 'Manage goals and milestones.'
                  : 'Manage requests from Slack, tickets and pull requests.'}
              </DialogDescription>
            </DialogHeader>
            <div className="overflow-y-auto px-2 pb-2">
              {panel === 'Goals' ? <GoalsTab work={work} /> : <ConnectorsTab work={work} />}
            </div>
            {guard.ask}
          </DialogContent>
        </Dialog>
      )}
    </>
  );
}
