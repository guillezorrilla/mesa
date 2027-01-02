import type { BotRuns } from '@mesa/core';
import { shortAgo } from '@mesa/core/browser';
import type { LucideIcon } from 'lucide-react';
import { type ReactNode, useId, useState } from 'react';
import { Switch } from '@/components/ui/switch';
import { SchedulerOffer } from '@/features/automations/scheduler/SchedulerStep';
import type { Scheduler } from '@/features/automations/scheduler/useScheduler';
import { useNow } from '@/lib/time/useNow';
import { cn } from '@/lib/utils';
import { inTrouble } from '../../checkResult';
import { useBotsContext } from '../../useBots';
import { HomeRow, RowValue } from '../home/HomeRow';
import { costWords, runWords } from '../runWords';

/**
 * One way the bot wakes by itself, in one line: its name and when it runs. A click opens how it is
 * doing and what can be set. Its switch comes with the pointer or the focus, and stays where what
 * it says must be seen: off, or failing. With no scheduler nothing runs, so none looks on, and
 * switching one on offers the install.
 */
export function WakeRow(props: {
  icon: LucideIcon;
  name: string;
  note?: string;
  /** When it runs, in a few words. */
  when?: string;
  /** The rule as a sentence. */
  sentence?: string;
  /** How often, or on which day. */
  control?: ReactNode;
  runs: BotRuns;
  on: boolean;
  /** Its bot is paused, so nothing runs. */
  paused: boolean;
  scheduler: Scheduler;
  disabled: boolean;
  onSwitch: (on: boolean) => void;
}) {
  const { name, runs, scheduler } = props;
  const on = props.on && !scheduler.missing;
  const [open, setOpen] = useState(false);
  const [offering, setOffering] = useState(false);
  const id = useId();
  const now = useNow();
  const failed = on && (runs.last?.status === 'failed' || inTrouble(runs.last?.checked));
  const off = useBotsContext()?.off;
  const shown = !on || failed;
  const value = failed ? `Failed ${shortAgo(runs.last?.at ?? '', now)}` : props.when;
  return (
    <li className="group/wake relative">
      <HomeRow
        mark={<props.icon aria-hidden className="text-muted-foreground" />}
        title={name}
        note={props.note}
        quiet={!on}
        aria-expanded={open}
        aria-controls={id}
        className={cn(
          'transition-[padding] duration-150 group-focus-within/wake:pr-13 group-hover/wake:pr-13 motion-reduce:transition-none',
          shown && 'pr-13',
        )}
        onClick={() => setOpen(!open)}
      >
        {value && <RowValue className={cn(failed && 'text-state-failed')}>{value}</RowValue>}
      </HomeRow>
      <Switch
        aria-label={name}
        checked={on}
        disabled={props.disabled || (!!off && !on)}
        className={cn(
          'absolute top-1.5 right-0 h-5 w-9 [&>span]:size-4',
          !shown && 'opacity-0 group-focus-within/wake:opacity-100 group-hover/wake:opacity-100',
        )}
        onCheckedChange={(next) => {
          if (next && scheduler.missing) {
            setOffering(true);
            setOpen(true);
          } else props.onSwitch(next);
        }}
      />
      {open && (
        <div id={id} className="space-y-1.5 pt-0.5 pb-2.5 pl-6.5 text-muted-foreground text-xs">
          {offering && scheduler.missing && (
            <SchedulerOffer
              scheduler={scheduler}
              onInstalled={() => {
                setOffering(false);
                if (!props.on) props.onSwitch(true);
              }}
              onDecline={() => {
                setOffering(false);
                setOpen(false);
              }}
            />
          )}
          {props.sentence && <p>{props.sentence}</p>}
          {!offering && (
            <p>
              {[(on || runs.last) && runWords(runs, now, on && props.paused), costWords(runs)]
                .filter(Boolean)
                .join(' · ') || 'Off'}
            </p>
          )}
          {props.control}
        </div>
      )}
    </li>
  );
}
