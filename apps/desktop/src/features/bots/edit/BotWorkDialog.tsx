import type { BotDetail } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { ConnectorsTab } from '../panel/connectors/ConnectorsTab';
import { GoalsTab } from '../panel/goals/GoalsTab';

/** These editors have forms of their own. Keep the bot draft mounted behind them. */
export function BotWorkDialog({ bot, refresh }: { bot: BotDetail; refresh: () => Promise<void> }) {
  const [panel, open] = useState<'Goals' | 'Who can ask'>();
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
        <ActionDialog
          testId="bot-work"
          title={panel}
          description={
            panel === 'Goals'
              ? 'Manage goals and milestones.'
              : 'Manage requests from Slack, tickets and pull requests.'
          }
          size="medium"
          finished
          submit={{ label: 'Close', testId: 'close-bot-work', disabled: false }}
          onCancel={() => open(undefined)}
        >
          {panel === 'Goals' ? <GoalsTab work={work} /> : <ConnectorsTab work={work} />}
        </ActionDialog>
      )}
    </>
  );
}
