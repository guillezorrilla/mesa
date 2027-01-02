import type { BotDetail } from '@mesa/core';
import { upperFirst } from '@mesa/core/browser';
import { CalendarCheck, CalendarDays, CalendarRange, HeartPulse } from 'lucide-react';
import { FoldGroup } from '@/components/lists/FoldGroup';
import { Muted } from '@/components/text/Muted';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { describeTiming, timingOf } from '@/features/automations/rules/timing';
import type { Scheduler } from '@/features/automations/scheduler/useScheduler';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import type { CallArgs, CommandName } from '@/lib/client';
import { EVERY, PRESETS } from '../runWords';
import { WakeRow } from './WakeRow';

const WEEKDAYS = ['monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday'];

/**
 * How the bot works on its goals by itself: its Heartbeat with its interval, and its daily, weekly
 * and monthly check-ins. Without a goal at work there is nothing to wake for, and all are off.
 */
export function ProactiveRows({
  bot,
  scheduler,
  onChanged,
}: {
  bot: BotDetail;
  scheduler: Scheduler;
  onChanged: () => Promise<void>;
}) {
  const run = useRun();
  const { act, acting } = useAct();
  const { name, proactive } = bot;
  const { heartbeat, weekly } = proactive;
  const aimless = !bot.goals.some((goal) => goal.state === 'active');
  /** One left on from before its last goal ended wakes nothing, so it shows as off. */
  const wakes = ({ on }: { on: boolean }) => on && !aimless;
  const disabled = acting || aimless;
  const change = <K extends CommandName>(command: K, ...args: CallArgs<K>) =>
    void act(async () => {
      if (await run(command, ...args)) await onChanged();
      return undefined;
    });
  const checkIn = (preset: 'daily' | 'weekly' | 'monthly', fallback: string) => {
    const rule = bot.rules.find((r) => r.preset === preset);
    return {
      when: rule?.cron ? describeTiming(timingOf(rule.cron)).summary : fallback,
      onSwitch: (on: boolean) => {
        if (rule) change(on ? 'automations.enable' : 'automations.disable', { name: rule.name });
        else
          change('bots.checkin', {
            name,
            preset,
            value: on ? (preset === 'weekly' ? 'monday' : 'on') : 'off',
          });
      },
    };
  };
  const weeklyRule = bot.rules.find((rule) => rule.preset === 'weekly');
  return (
    <FoldGroup name="Works on its own">
      <Muted size="xs" className="pb-1">
        Heartbeat does the next step toward its goals. Check-ins read its milestones, write a weekly
        report and review the goals each month. Each wake uses tokens.
      </Muted>
      <ul>
        <WakeRow
          icon={HeartPulse}
          name={PRESETS.heartbeat}
          when={EVERY.find(([every]) => every === (heartbeat.every ?? '1h'))?.[1]}
          scheduler={scheduler}
          runs={heartbeat}
          on={wakes(heartbeat)}
          paused={!!bot.paused}
          disabled={disabled}
          onSwitch={(on) => change('bots.heartbeat', { name, on })}
          control={
            wakes(heartbeat) && (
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
          name={PRESETS.daily}
          {...checkIn('daily', 'Every day')}
          scheduler={scheduler}
          runs={proactive.daily}
          on={wakes(proactive.daily)}
          paused={!!bot.paused}
          disabled={disabled}
        />
        <WakeRow
          icon={CalendarDays}
          name={PRESETS.weekly}
          {...checkIn('weekly', 'Mondays')}
          scheduler={scheduler}
          runs={weekly}
          on={wakes(weekly)}
          paused={!!bot.paused}
          disabled={disabled}
          control={
            wakes(weekly) &&
            (!weeklyRule || /^0 9 \* \* [0-6]$/.test(weeklyRule.cron ?? '')) && (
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
                    {upperFirst(day)}s
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            )
          }
        />
        <WakeRow
          icon={CalendarRange}
          name={PRESETS.monthly}
          {...checkIn('monthly', 'Every month')}
          scheduler={scheduler}
          runs={proactive.monthly}
          on={wakes(proactive.monthly)}
          paused={!!bot.paused}
          disabled={disabled}
        />
      </ul>
      {aimless && (
        <Muted size="xs" className="pt-1">
          Give it a goal first: it wakes by itself to work toward one.
        </Muted>
      )}
    </FoldGroup>
  );
}
