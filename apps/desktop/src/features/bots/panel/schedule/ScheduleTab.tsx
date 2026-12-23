import { Muted } from '@/components/text/Muted';
import { SchedulerStep } from '@/features/automations/scheduler/SchedulerStep';
import { useScheduler } from '@/features/automations/scheduler/useScheduler';
import type { BotWork } from '../useBotWork';
import { AutomationRows } from './AutomationRows';
import { ProactiveRows } from './ProactiveRows';

/** What wakes the bot with nobody asking: its Heartbeat and check-ins, then its own rules. */
export function ScheduleTab({ work }: { work: BotWork }) {
  const { bot, detail, refresh } = work;
  const scheduler = useScheduler();
  return (
    <div className="space-y-4 px-4 pt-3 pb-4">
      <SchedulerStep scheduler={scheduler} onInstalled={() => void refresh()} />
      {detail ? (
        <div className={bot.paused ? 'space-y-4 opacity-60' : 'space-y-4'}>
          <ProactiveRows bot={detail} scheduler={scheduler} onChanged={refresh} />
          <AutomationRows bot={detail} scheduler={scheduler} onChanged={refresh} />
        </div>
      ) : (
        <Muted>Loading its schedule...</Muted>
      )}
    </div>
  );
}
