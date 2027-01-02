import { Muted } from '@/components/text/Muted';
import { useScheduler } from '@/features/automations/scheduler/useScheduler';
import { BotScheduler } from '../../BotScheduler';
import type { BotWork } from '../useBotWork';
import { AutomationRows } from './AutomationRows';
import { LookRow } from './LookRow';
import { ProactiveRows } from './ProactiveRows';
import { WaitRows } from './WaitRows';

/** What wakes the bot with nobody asking: its own rules, what it waits for, then its check-ins. */
export function ScheduleTab({ work }: { work: Pick<BotWork, 'bot' | 'detail' | 'refresh'> }) {
  const { bot, detail, refresh } = work;
  const scheduler = useScheduler();
  return (
    <div className="space-y-4 px-4 pt-3 pb-4">
      <BotScheduler full scheduler={scheduler} onInstalled={() => void refresh()} />
      {detail ? (
        <div className={bot.paused ? 'space-y-4 opacity-60' : 'space-y-4'}>
          <AutomationRows bot={detail} scheduler={scheduler} onChanged={refresh} />
          <WaitRows bot={detail} onChanged={refresh} />
          <ProactiveRows bot={detail} scheduler={scheduler} onChanged={refresh} />
          <LookRow bot={bot} scheduler={scheduler} />
        </div>
      ) : (
        <Muted>Loading its schedule...</Muted>
      )}
    </div>
  );
}
