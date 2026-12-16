import type { BotDetail } from '@mesa/core';
import { CalendarCheck, CalendarDays, CalendarRange, HeartPulse } from 'lucide-react';
import { Muted } from '@/components/Muted';
import { SectionLabel } from '@/components/SectionLabel';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import type { CallArgs, CommandName } from '@/lib/client';
import { useAct } from '@/lib/useAct';
import { useRun } from '@/lib/useCommand';
import { WakeRow } from './WakeRow';

/** The intervals of a Heartbeat (rust/mesa-core/src/bots/proactive.rs). */
const EVERY = [
  ['30m', 'Every 30 minutes'],
  ['1h', 'Every hour'],
  ['2h', 'Every 2 hours'],
  ['4h', 'Every 4 hours'],
] as const;
const WEEKDAYS = ['monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday'];
const capital = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);

/**
 * How the bot works on its goals by itself: its Heartbeat with its interval, and its daily, weekly
 * and monthly check-ins. Without a goal at work there is nothing to wake for, and all are off.
 */
export function ProactiveRows({
  bot,
  onChanged,
}: {
  bot: BotDetail;
  onChanged: () => Promise<void>;
}) {
  const run = useRun();
  const { act, acting } = useAct();
  const { name, proactive } = bot;
  const { heartbeat, weekly } = proactive;
  const aimless = !bot.goals.some((goal) => goal.state === 'active');
  const disabled = acting || aimless;
  const change = <K extends CommandName>(command: K, ...args: CallArgs<K>) =>
    void act(async () => {
      if (await run(command, ...args)) await onChanged();
      return undefined;
    });
  return (
    <section aria-label="Proactive" className="space-y-1.5">
      <SectionLabel>Proactive</SectionLabel>
      <ul className="divide-y rounded-lg border">
        <WakeRow
          icon={HeartPulse}
          name="Heartbeat"
          runs={heartbeat}
          on={heartbeat.on}
          disabled={disabled}
          onSwitch={(on) => change('bots.heartbeat', { name, on })}
          control={
            heartbeat.on && (
              <NativeSelect
                size="sm"
                aria-label="Heartbeat interval"
                className="h-7 py-0 text-xs"
                value={heartbeat.every ?? '1h'}
                disabled={disabled}
                onChange={({ target }) =>
                  change('bots.heartbeat', { name, on: true, every: target.value })
                }
              >
                {EVERY.map(([every, label]) => (
                  <NativeSelectOption key={every} value={every}>
                    {label}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            )
          }
        />
        <WakeRow
          icon={CalendarCheck}
          name="Daily check-in"
          runs={proactive.daily}
          on={proactive.daily.on}
          disabled={disabled}
          onSwitch={(on) =>
            change('bots.checkin', { name, preset: 'daily', value: on ? 'on' : 'off' })
          }
        />
        <WakeRow
          icon={CalendarDays}
          name="Weekly check-in"
          runs={weekly}
          on={weekly.on}
          disabled={disabled}
          onSwitch={(on) =>
            change('bots.checkin', {
              name,
              preset: 'weekly',
              value: on ? (weekly.weekday ?? 'monday') : 'off',
            })
          }
          control={
            weekly.on && (
              <NativeSelect
                size="sm"
                aria-label="Weekly check-in day"
                className="h-7 py-0 text-xs"
                value={weekly.weekday ?? 'monday'}
                disabled={disabled}
                onChange={({ target }) =>
                  change('bots.checkin', { name, preset: 'weekly', value: target.value })
                }
              >
                {WEEKDAYS.map((day) => (
                  <NativeSelectOption key={day} value={day}>
                    {capital(day)}s
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            )
          }
        />
        <WakeRow
          icon={CalendarRange}
          name="Monthly check-in"
          runs={proactive.monthly}
          on={proactive.monthly.on}
          disabled={disabled}
          onSwitch={(on) =>
            change('bots.checkin', { name, preset: 'monthly', value: on ? 'on' : 'off' })
          }
        />
      </ul>
      {aimless && (
        <Muted size="xs">Give it a goal first: it wakes by itself to work toward one.</Muted>
      )}
    </section>
  );
}
