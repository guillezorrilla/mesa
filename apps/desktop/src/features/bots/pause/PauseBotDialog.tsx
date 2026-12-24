import type { Bot } from '@mesa/core';
import { TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Checkbox } from '@/components/ui/checkbox';
import { useAct } from '@/lib/calls/useAct';
import { useNow } from '@/lib/time/useNow';
import { botActivity, runningWorkers } from '../botActivity';
import { botLabel } from '../botName';
import type { Bots } from '../useBots';
import { usePauses } from './usePauses';

/** Asks before a bot is paused: what waits meanwhile, and whether its running workers stop too. */
export function PauseBotDialog({ bots, bot }: { bots: Bots; bot: Bot }) {
  const now = useNow();
  const { act, acting } = useAct();
  const { pause } = usePauses(bots);
  const [stop, setStop] = useState(false);
  const running = runningWorkers(botActivity(bot, bots.sessions, now));
  const one = running === 1;
  return (
    <ActionDialog
      testId="pause-bot-dialog"
      title={`Pause ${botLabel(bot.name)}?`}
      description="Its rules, check-ins and new messages wait until you resume it."
      submit={{ label: 'Pause', testId: 'pause-bot', disabled: acting }}
      onCancel={() => bots.closeDialog()}
      onSubmit={() =>
        void act(async () => {
          if (await pause(bot.name, stop && running > 0)) bots.closeDialog();
          return undefined;
        })
      }
    >
      {running > 0 && (
        <div className="space-y-2.5 text-sm">
          <p className="flex gap-2">
            <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-state-waiting" />
            {running} {one ? 'worker is' : 'workers are'} still running. A pause does not stop{' '}
            {one ? 'it' : 'them'}.
          </p>
          {/* biome-ignore lint/a11y/noLabelWithoutControl: the checkbox is the control */}
          <label className="flex items-center gap-2 pl-6">
            <Checkbox checked={stop} onCheckedChange={(on) => setStop(on === true)} />
            Stop {one ? 'it' : 'them'} too
          </label>
        </div>
      )}
    </ActionDialog>
  );
}
