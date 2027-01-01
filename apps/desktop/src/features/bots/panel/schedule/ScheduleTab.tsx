import { Muted } from '@/components/text/Muted';
import { useScheduler } from '@/features/automations/scheduler/useScheduler';
import { BotScheduler } from '../../BotScheduler';
import type { BotWork } from '../useBotWork';
import { AutomationRows } from './AutomationRows';
import { ProactiveRows } from './ProactiveRows';
import { WaitRows } from './WaitRows';

/** What wakes the bot with nobody asking: its own rules, what it waits for, then its check-ins. */
export function ScheduleTab({
  work,
  editing,
}: {
  editing?: boolean;
  work: Pick<BotWork, 'bot' | 'detail' | 'refresh'>;
}) {
  const { bot, detail, refresh } = work;
  const scheduler = useScheduler();
  return (
    <div className={editing ? 'space-y-3' : 'space-y-4 px-4 pt-3 pb-4'}>
      <BotScheduler scheduler={scheduler} onInstalled={() => void refresh()} />
      {detail ? (
        <div className={bot.paused ? 'space-y-4 opacity-60' : 'space-y-4'}>
          <AutomationRows
            bot={detail}
            scheduler={scheduler}
            onChanged={refresh}
            editing={editing}
          />
          {!editing && <WaitRows bot={detail} onChanged={refresh} />}
          {(!editing || detail.goals.length > 0 || detail.rules.some((rule) => rule.preset)) && (
            <ProactiveRows bot={detail} scheduler={scheduler} onChanged={refresh} />
          )}
        </div>
      ) : (
        <Muted>Loading its schedule...</Muted>
      )}
    </div>
  );
}
